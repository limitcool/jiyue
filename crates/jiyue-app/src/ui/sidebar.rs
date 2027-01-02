//! Activity bar (42px) and modular left sidebar (236px): files/tags, search, journal, memos, bookmarks.

use super::{folder_key, path_parts};
use std::collections::BTreeMap;
use std::rc::Rc;

use gpui::{
    AnyElement, ClickEvent, Context, DragMoveEvent, ElementId, Entity, FontWeight, IntoElement,
    KeyDownEvent, MouseButton, MouseDownEvent, SharedString, WindowControlArea, div, img,
    prelude::*, px,
};

use super::files_ui::{self, Target};
use super::icons::icon;
use super::widgets::controls::{self, IconBtnSize, PickIndex, icon_button_sized};
use super::widgets::line_input::LineInput;
use super::widgets::overlay;
use crate::theme::{
    ACTIVITY_BAR_WIDTH, ActiveTheme, AppearanceMode, HEADER_HEIGHT, ICON_GAP, ICON_SIZE, RADIUS_L,
    RADIUS_M, RADIUS_S, ROW_HEIGHT, SIDEBAR_WIDTH, ThemeKind,
};
use crate::{AppCommand, RustdianApp, ViewportMode};

const THEME_POPOVER_W: f32 = 244.0;
const THEME_POPOVER_H: f32 = 276.0;

#[derive(Clone, Copy, Debug)]
struct ThemePopover {
    anchor: (f32, f32),
    win: (f32, f32),
    from_rail: bool,
}

/// Open state for the sidebar theme quick-switch popover.
#[derive(Default)]
pub struct ThemeMenuState {
    popover: Option<ThemePopover>,
}

/// Whether the sidebar theme quick-switch popover is currently open.
pub fn is_theme_menu_open(app: &RustdianApp) -> bool {
    app.ext.theme_menu.popover.is_some()
}

fn theme_popover_rect(from_rail: bool, anchor: (f32, f32), win: (f32, f32)) -> (f32, f32) {
    if from_rail {
        let x = (ACTIVITY_BAR_WIDTH + 8.0).min((win.0 - THEME_POPOVER_W - 8.0).max(8.0));
        let y = (win.1 - THEME_POPOVER_H - 12.0).max(8.0);
        (x, y)
    } else {
        overlay::place_popover(
            (anchor.0, anchor.1, 1.0, 22.0),
            (THEME_POPOVER_W, THEME_POPOVER_H),
            win,
            overlay::EDGE_MARGIN,
        )
    }
}

/// Returns `(is_active_now, is_standby_pref)` for one theme option row.
fn theme_row_state(
    mode: AppearanceMode,
    active: ThemeKind,
    light_pref: ThemeKind,
    dark_pref: ThemeKind,
    kind: ThemeKind,
) -> (bool, bool) {
    let is_active_now = active == kind;
    let is_standby_pref = mode == AppearanceMode::System
        && !is_active_now
        && (kind == light_pref || kind == dark_pref);
    (is_active_now, is_standby_pref)
}

fn toggle_theme_menu(
    app: &mut RustdianApp,
    from_rail: bool,
    anchor: (f32, f32),
    window: &gpui::Window,
) {
    if app.ext.theme_menu.popover.is_some() {
        app.ext.theme_menu.popover = None;
        crate::config_store::sync_ui(app);
        return;
    }
    let size = window.viewport_size();
    let win = (f32::from(size.width), f32::from(size.height));
    app.ext.theme_menu.popover = Some(ThemePopover {
        anchor,
        win,
        from_rail,
    });
}

fn close_theme_menu(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    app.ext.theme_menu.popover = None;
    crate::config_store::sync_ui(app);
    cx.notify();
}

/// Overlay layer for the sidebar palette quick-switch popover.
/// Stays open while trying modes/themes and flushes config once on close for zero-jank switching.
pub fn theme_menu_overlay(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> Option<AnyElement> {
    let pop = app.ext.theme_menu.popover?;
    let t = app.theme;
    let (x, y) = theme_popover_rect(pop.from_rail, pop.anchor, pop.win);

    let mode = app.theme_mode;
    let active = app.theme.kind;
    let light_pref = app.light_theme;
    let dark_pref = app.dark_theme;
    let system_is_dark = app.system_is_dark;

    let mode_idx = match mode {
        AppearanceMode::System => 0,
        AppearanceMode::Light => 1,
        AppearanceMode::Dark => 2,
    };
    let sys_lbl = crate::t!("settings-appearance-system");
    let light_lbl = crate::t!("settings-appearance-light");
    let dark_lbl = crate::t!("settings-appearance-dark");
    let mode_opts = [sys_lbl.as_str(), light_lbl.as_str(), dark_lbl.as_str()];
    let mode_entity = cx.entity();
    let on_mode: PickIndex = Rc::new(move |idx: &usize, _, cx| {
        let next = match *idx {
            0 => AppearanceMode::System,
            1 => AppearanceMode::Light,
            _ => AppearanceMode::Dark,
        };
        mode_entity.update(cx, |this, cx| {
            this.run_command(AppCommand::SetAppearanceMode(next));
            cx.notify();
        });
    });

    let build_group = |title: String, kinds: &[ThemeKind], cx: &mut Context<RustdianApp>| {
        let mut group = div().flex().flex_col().gap(px(2.0)).child(
            div()
                .px(px(6.0))
                .pb(px(2.0))
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.tx3)
                .child(SharedString::from(title)),
        );
        for &kind in kinds {
            let preview = ActiveTheme::from_kind(kind);
            let (is_active_now, is_standby_pref) =
                theme_row_state(mode, active, light_pref, dark_pref, kind);
            let swatch = div()
                .flex_none()
                .size(px(18.0))
                .rounded_full()
                .bg(preview.surface)
                .border_1()
                .border_color(if is_active_now {
                    t.ac
                } else {
                    preview.border_strong
                })
                .flex()
                .items_center()
                .justify_center()
                .child(div().size(px(7.0)).rounded_full().bg(preview.ac));
            let row = div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .h(px(32.0))
                .px(px(8.0))
                .rounded(px(RADIUS_M))
                .cursor_pointer()
                .when(is_active_now, |d| d.bg(t.ac_soft))
                .when(!is_active_now, |d| d.hover(|s| s.bg(t.hover)))
                .child(swatch)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(13.0))
                        .font_weight(if is_active_now {
                            FontWeight::MEDIUM
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(if is_active_now { t.ac } else { t.tx })
                        .child(SharedString::from(kind.localized_name())),
                )
                .when(is_active_now, |d| d.child(icon("check", 14.0, t.ac)))
                .when(is_standby_pref, |d| d.child(icon("check", 12.5, t.tx3)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        let keep_system = this.theme_mode == AppearanceMode::System
                            && kind.is_dark() == system_is_dark;
                        if keep_system {
                            if kind.is_dark() {
                                this.run_command(AppCommand::SetDarkTheme(kind));
                            } else {
                                this.run_command(AppCommand::SetLightTheme(kind));
                            }
                        } else {
                            this.run_command(AppCommand::SetTheme(kind));
                        }
                        cx.notify();
                    }),
                );
            group = group.child(row);
        }
        group
    };

    let light_group = build_group(
        crate::t!("settings-light-theme"),
        &ThemeKind::light_themes(),
        cx,
    );
    let dark_group = build_group(
        crate::t!("settings-dark-theme"),
        &ThemeKind::dark_themes(),
        cx,
    );

    let card = div()
        .absolute()
        .left(px(x))
        .top(px(y))
        .w(px(THEME_POPOVER_W))
        .p(px(10.0))
        .flex()
        .flex_col()
        .gap(px(10.0))
        .rounded(px(RADIUS_L))
        .border_1()
        .border_color(t.border_default)
        .bg(t.elevated)
        .shadow(t.shadow_popover())
        .font_family(crate::ui::fonts::ui_name())
        .text_color(t.tx)
        .child(controls::segmented_full(&t, &mode_opts, mode_idx, on_mode))
        .child(light_group)
        .child(div().w_full().h(px(1.0)).bg(t.border_subtle))
        .child(dark_group)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());

    let close = cx.listener(|this, _, _, cx| close_theme_menu(this, cx));
    Some(
        div()
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(MouseButton::Left, close)
            .child(card)
            .into_any_element(),
    )
}

/// Handles keyboard navigation while the theme quick-switch popover is open.
pub fn handle_theme_menu_key(
    app: &mut RustdianApp,
    ev: &KeyDownEvent,
    cx: &mut Context<RustdianApp>,
) -> bool {
    if !is_theme_menu_open(app) {
        return false;
    }
    let key = ev.keystroke.key.as_str();
    match key {
        "escape" | "enter" => {
            close_theme_menu(app, cx);
            true
        }
        "down" | "up" => {
            let order = [
                ThemeKind::Paper,
                ThemeKind::Fog,
                ThemeKind::Ink,
                ThemeKind::Moss,
                ThemeKind::Graphite,
            ];
            let cur = order.iter().position(|&k| k == app.theme.kind).unwrap_or(0);
            let next_idx = if key == "down" {
                (cur + 1) % order.len()
            } else {
                (cur + order.len() - 1) % order.len()
            };
            app.run_command(AppCommand::SetTheme(order[next_idx]));
            cx.notify();
            true
        }
        _ => false,
    }
}

/// Which module is active inside the left sidebar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SidebarTab {
    #[default]
    Files,
    Search,
    Journal,
    Memos,
    Miniflux,
    Bookmarks,
}

/// Height of the tag block: five 28px rows, then it scrolls.
const TAG_BLOCK_MAX_H: f32 = 140.0;

/// Renders the fixed 42px left activity bar spanning the full window height.
pub fn render_activity_bar(
    app: &RustdianApp,
    window: &gpui::Window,
    cx: &mut Context<RustdianApp>,
) -> impl IntoElement + use<> {
    let t = app.theme;
    let m = app.ui_style.metrics();
    let insets = super::tabbar::mac_titlebar_insets_for(
        cfg!(target_os = "macos"),
        window.is_fullscreen(),
        app.left_sidebar_open,
        m.hide_activity_bar,
    );

    let rail_tab_btn = |icon_name: &'static str, tab: SidebarTab| {
        let active = app.left_sidebar_open
            && app.sidebar_tab == tab
            && if tab == SidebarTab::Miniflux {
                matches!(
                    app.viewport_mode,
                    ViewportMode::Editor | ViewportMode::Miniflux
                )
            } else {
                app.viewport_mode == ViewportMode::Editor
            };
        div()
            .id(ElementId::Name(SharedString::from(format!(
                "rail_tab_{icon_name}"
            ))))
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .flex_none()
            .size(px(30.0))
            .rounded(px(RADIUS_M))
            .cursor_pointer()
            .when(active, |d| {
                d.bg(t.ac_soft).child(
                    div()
                        .absolute()
                        .left_0()
                        .top(px(7.0))
                        .w(px(2.0))
                        .h(px(16.0))
                        .rounded_r(px(1.0))
                        .bg(t.ac),
                )
            })
            .when(!active, |d| d.hover(|s| s.bg(t.hover)))
            .child(icon(icon_name, 16.0, if active { t.ac } else { t.tx3 }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    if tab == SidebarTab::Miniflux {
                        if this.left_sidebar_open
                            && this.sidebar_tab == SidebarTab::Miniflux
                            && this.viewport_mode != ViewportMode::GraphView
                        {
                            this.left_sidebar_open = false;
                            crate::config_store::sync_ui(this);
                        } else {
                            this.sidebar_tab = SidebarTab::Miniflux;
                            this.left_sidebar_open = true;
                            if this.ext.miniflux.selected_entry_id.is_some() {
                                this.viewport_mode = ViewportMode::Miniflux;
                            }
                            if this.ext.miniflux.entries.is_empty() && !this.ext.miniflux.loading {
                                super::miniflux_ui::refresh_all(this, false, cx);
                            }
                            crate::config_store::sync_ui(this);
                        }
                    } else if this.left_sidebar_open
                        && this.sidebar_tab == tab
                        && this.viewport_mode == ViewportMode::Editor
                    {
                        this.left_sidebar_open = false;
                        crate::config_store::sync_ui(this);
                    } else {
                        this.viewport_mode = ViewportMode::Editor;
                        this.sidebar_tab = tab;
                        this.left_sidebar_open = true;
                        crate::config_store::sync_ui(this);
                        if tab == SidebarTab::Search {
                            super::search_ui::focus_sidebar_input(this, cx);
                        }
                    }
                    cx.notify();
                }),
            )
    };

    let graph_on = app.viewport_mode == ViewportMode::GraphView;
    let graph_btn = div()
        .id("rail_graph")
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .flex_none()
        .size(px(30.0))
        .rounded(px(RADIUS_M))
        .cursor_pointer()
        .when(graph_on, |d| {
            d.bg(t.ac_soft).child(
                div()
                    .absolute()
                    .left_0()
                    .top(px(7.0))
                    .w(px(2.0))
                    .h(px(16.0))
                    .rounded_r(px(1.0))
                    .bg(t.ac),
            )
        })
        .when(!graph_on, |d| d.hover(|s| s.bg(t.hover)))
        .child(icon("affiliate", 16.0, if graph_on { t.ac } else { t.tx3 }))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                this.viewport_mode = if this.viewport_mode == ViewportMode::GraphView {
                    ViewportMode::Editor
                } else {
                    ViewportMode::GraphView
                };
                cx.notify();
            }),
        );

    let rail_action_btn = |id: &'static str, icon_name: &'static str| {
        div()
            .id(id)
            .flex()
            .items_center()
            .justify_center()
            .flex_none()
            .size(px(30.0))
            .rounded(px(RADIUS_M))
            .cursor_pointer()
            .hover(|s| s.bg(t.hover))
            .child(icon(icon_name, 16.0, t.tx3))
    };

    let logo_btn = div()
        .id("rail_vault_logo")
        .flex()
        .items_center()
        .justify_center()
        .size(px(30.0))
        .rounded(px(RADIUS_M))
        .cursor_pointer()
        .hover(|s| s.bg(t.hover))
        .child(logo_mark())
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                let pos = (f32::from(ev.position.x), f32::from(ev.position.y));
                super::vaults_ui::open_menu(this, pos, window);
                cx.stop_propagation();
                cx.notify();
            }),
        );

    let miniflux_on = super::miniflux_ui::is_enabled(app);
    let stats_on = app.viewport_mode == ViewportMode::Stats;
    let stats_btn = div()
        .id("rail_stats")
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .flex_none()
        .size(px(30.0))
        .rounded(px(RADIUS_M))
        .cursor_pointer()
        .when(stats_on, |d| {
            d.bg(t.ac_soft).child(
                div()
                    .absolute()
                    .left_0()
                    .top(px(7.0))
                    .w(px(2.0))
                    .h(px(16.0))
                    .rounded_r(px(1.0))
                    .bg(t.ac),
            )
        })
        .when(!stats_on, |d| d.hover(|s| s.bg(t.hover)))
        .tooltip(overlay::tooltip(t, crate::t!("stats-title")))
        .child(icon("clock", 16.0, if stats_on { t.ac } else { t.tx3 }))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                if this.viewport_mode == ViewportMode::Stats {
                    this.viewport_mode = ViewportMode::Editor;
                } else {
                    this.dispatch_ext(
                        super::ext::ExtCommand::Stats(super::stats_ui::Command::Open),
                        cx,
                    );
                }
                cx.notify();
            }),
        );

    let props_on = app.viewport_mode == ViewportMode::PropsTable;
    let props_btn = div()
        .id("rail_props_table")
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .flex_none()
        .size(px(30.0))
        .rounded(px(RADIUS_M))
        .cursor_pointer()
        .when(props_on, |d| {
            d.bg(t.ac_soft).child(
                div()
                    .absolute()
                    .left_0()
                    .top(px(7.0))
                    .w(px(2.0))
                    .h(px(16.0))
                    .rounded_r(px(1.0))
                    .bg(t.ac),
            )
        })
        .when(!props_on, |d| d.hover(|s| s.bg(t.hover)))
        .tooltip(overlay::tooltip(t, crate::t!("props-table-title")))
        .child(icon("table", 16.0, if props_on { t.ac } else { t.tx3 }))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                if this.viewport_mode == ViewportMode::PropsTable {
                    this.viewport_mode = ViewportMode::Editor;
                } else {
                    this.dispatch_ext(
                        super::ext::ExtCommand::PropsTable(super::props_table_ui::Command::Open),
                        cx,
                    );
                }
                cx.notify();
            }),
        );

    let clip_btn = div()
        .id("rail_web_clip")
        .flex()
        .items_center()
        .justify_center()
        .flex_none()
        .size(px(30.0))
        .rounded(px(RADIUS_M))
        .cursor_pointer()
        .hover(|s| s.bg(t.hover))
        .tooltip(overlay::tooltip(t, crate::t!("clipper-title")))
        .child(icon("globe", 16.0, t.tx3))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                this.dispatch_ext(
                    super::ext::ExtCommand::Clipper(super::clipper_ui::Command::Open),
                    cx,
                );
                cx.notify();
            }),
        );

    let rail_tabs = div()
        .flex()
        .flex_col()
        .items_center()
        .pt(px(if insets.reserve_activity_top {
            4.0
        } else {
            6.0
        }))
        .gap(px(4.0))
        .child(rail_tab_btn("folder", SidebarTab::Files))
        .child(rail_tab_btn("search", SidebarTab::Search))
        .child(rail_tab_btn("calendar", SidebarTab::Journal))
        .child(rail_tab_btn("checkbox", SidebarTab::Memos))
        .when(miniflux_on, |d| {
            d.child(rail_tab_btn("rss", SidebarTab::Miniflux))
        })
        .child(rail_tab_btn("bookmark", SidebarTab::Bookmarks))
        .child(div().w(px(20.0)).h(px(1.0)).my(px(4.0)).bg(t.border_subtle))
        .child(graph_btn)
        .child(stats_btn)
        .child(props_btn)
        .child(clip_btn);

    let lock_on = app.ext.security.config.lock_enabled;
    let rail_actions = div()
        .mt_auto()
        .pb(px(8.0))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(4.0))
        .when(lock_on, |d| {
            d.child(rail_action_btn("rail_lock", "shield").on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    super::security_ui::lock::lock_now(this, cx);
                    cx.notify();
                }),
            ))
        })
        .child(rail_action_btn("rail_trash", "trash").on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                files_ui::open_trash_view(this, cx);
            }),
        ))
        .child({
            let theme_open = is_theme_menu_open(app);
            div()
                .id("rail_theme")
                .flex()
                .items_center()
                .justify_center()
                .flex_none()
                .size(px(30.0))
                .rounded(px(RADIUS_M))
                .cursor_pointer()
                .when(theme_open, |d| d.bg(t.ac_soft))
                .when(!theme_open, |d| {
                    d.hover(|s| s.bg(t.hover)).tooltip(overlay::tooltip(
                        t,
                        format!(
                            "{} · {}",
                            crate::t!("palette-cycle-theme"),
                            t.kind.localized_name()
                        ),
                    ))
                })
                .child(icon("palette", 16.0, if theme_open { t.ac } else { t.tx3 }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        toggle_theme_menu(
                            this,
                            true,
                            (f32::from(ev.position.x), f32::from(ev.position.y)),
                            window,
                        );
                        cx.notify();
                    }),
                )
        })
        .child({
            let has_update = matches!(
                app.settings.update,
                crate::update::UpdateState::Available(_) | crate::update::UpdateState::Ready { .. }
            );
            rail_action_btn("rail_settings", "settings")
                .relative()
                .when(has_update, |d| {
                    d.tooltip(super::widgets::overlay::tooltip(
                        t,
                        crate::t!("update-dot-tooltip"),
                    ))
                    .child(
                        div()
                            .absolute()
                            .top(px(4.0))
                            .right(px(4.0))
                            .size(px(7.0))
                            .rounded_full()
                            .bg(t.ac)
                            .border_1()
                            .border_color(t.canvas),
                    )
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.run_command(AppCommand::OpenSettings);
                        cx.notify();
                    }),
                )
        });

    if insets.reserve_activity_top {
        div()
            .flex()
            .flex_col()
            .items_center()
            .flex_none()
            .w(px(ACTIVITY_BAR_WIDTH))
            .h_full()
            .child(
                div()
                    .flex_none()
                    .w_full()
                    .h(px(HEADER_HEIGHT))
                    .bg(if m.soft_dividers { t.canvas } else { t.panel })
                    .when(!m.soft_dividers, |d| {
                        d.border_b_1().border_color(t.border_subtle)
                    })
                    .occlude()
                    .window_control_area(WindowControlArea::Drag)
                    .on_mouse_down(MouseButton::Left, super::tabbar::title_click()),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .flex_1()
                    .w_full()
                    .pt(px(8.0))
                    .bg(t.canvas)
                    .when(!m.soft_dividers, |d| {
                        d.border_r_1().border_color(t.border_subtle)
                    })
                    .child(logo_btn)
                    .child(rail_tabs)
                    .child(rail_actions),
            )
    } else {
        div()
            .flex()
            .flex_col()
            .items_center()
            .flex_none()
            .w(px(ACTIVITY_BAR_WIDTH))
            .h_full()
            .bg(t.canvas)
            .when(!m.soft_dividers, |d| {
                d.border_r_1().border_color(t.border_subtle)
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_none()
                    .w_full()
                    .h(px(HEADER_HEIGHT))
                    .child(logo_btn),
            )
            .child(rail_tabs)
            .child(rail_actions)
    }
}

/// Compact horizontal module bar shown inside the sidebar when the activity rail is hidden (`Minimal` style).
fn minimal_nav_strip(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> impl IntoElement + use<> {
    let t = app.theme;
    let tab_btn = |icon_name: &'static str, tab: SidebarTab| {
        let on = app.sidebar_tab == tab
            && if tab == SidebarTab::Miniflux {
                matches!(
                    app.viewport_mode,
                    ViewportMode::Editor | ViewportMode::Miniflux
                )
            } else {
                app.viewport_mode == ViewportMode::Editor
            };
        div()
            .id(ElementId::Name(SharedString::from(format!(
                "min_nav_{icon_name}"
            ))))
            .flex()
            .items_center()
            .justify_center()
            .size(px(24.0))
            .rounded(px(RADIUS_S))
            .cursor_pointer()
            .when(on, |d| d.bg(t.ac_soft))
            .when(!on, |d| d.hover(|s| s.bg(t.hover)))
            .child(icon(icon_name, 14.0, if on { t.ac } else { t.tx3 }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    if tab == SidebarTab::Miniflux {
                        this.sidebar_tab = SidebarTab::Miniflux;
                        if this.ext.miniflux.selected_entry_id.is_some() {
                            this.viewport_mode = ViewportMode::Miniflux;
                        }
                        if this.ext.miniflux.entries.is_empty() && !this.ext.miniflux.loading {
                            super::miniflux_ui::refresh_all(this, false, cx);
                        }
                    } else {
                        this.viewport_mode = ViewportMode::Editor;
                        this.sidebar_tab = tab;
                    }
                    crate::config_store::sync_ui(this);
                    if tab == SidebarTab::Search {
                        super::search_ui::focus_sidebar_input(this, cx);
                    }
                    cx.notify();
                }),
            )
    };
    let graph_on = app.viewport_mode == ViewportMode::GraphView;
    let act_btn = |id: &'static str, icon_name: &'static str, active: bool| {
        div()
            .id(id)
            .flex()
            .items_center()
            .justify_center()
            .size(px(24.0))
            .rounded(px(RADIUS_S))
            .cursor_pointer()
            .when(active, |d| d.bg(t.ac_soft))
            .when(!active, |d| d.hover(|s| s.bg(t.hover)))
            .child(icon(icon_name, 14.0, if active { t.ac } else { t.tx3 }))
    };

    div()
        .flex()
        .items_center()
        .justify_between()
        .flex_none()
        .px(px(8.0))
        .pb(px(6.0))
        .pt(px(2.0))
        .gap(px(1.0))
        .child(tab_btn("folder", SidebarTab::Files))
        .child(tab_btn("search", SidebarTab::Search))
        .child(tab_btn("calendar", SidebarTab::Journal))
        .child(tab_btn("checkbox", SidebarTab::Memos))
        .when(super::miniflux_ui::is_enabled(app), |d| {
            d.child(tab_btn("rss", SidebarTab::Miniflux))
        })
        .child(tab_btn("bookmark", SidebarTab::Bookmarks))
        .child(
            act_btn("min_nav_graph", "affiliate", graph_on).on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.viewport_mode = if this.viewport_mode == ViewportMode::GraphView {
                        ViewportMode::Editor
                    } else {
                        ViewportMode::GraphView
                    };
                    cx.notify();
                }),
            ),
        )
        .child(act_btn("min_nav_trash", "trash", false).on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                files_ui::open_trash_view(this, cx);
            }),
        ))
        .child({
            let theme_open = is_theme_menu_open(app);
            act_btn("min_nav_theme", "palette", theme_open)
                .when(!theme_open, |d| {
                    d.tooltip(overlay::tooltip(
                        t,
                        format!(
                            "{} · {}",
                            crate::t!("palette-cycle-theme"),
                            t.kind.localized_name()
                        ),
                    ))
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        toggle_theme_menu(
                            this,
                            false,
                            (f32::from(ev.position.x), f32::from(ev.position.y)),
                            window,
                        );
                        cx.notify();
                    }),
                )
        })
        .child(
            act_btn("min_nav_settings", "settings", false).on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.run_command(AppCommand::OpenSettings);
                    cx.notify();
                }),
            ),
        )
}

/// Renders the modular 236px left sidebar panel.
pub fn render_sidebar(
    app: &RustdianApp,
    window: &gpui::Window,
    cx: &mut Context<RustdianApp>,
) -> impl IntoElement + use<> {
    let t = app.theme;
    let m = app.ui_style.metrics();
    let tab = app.sidebar_tab;
    let insets = super::tabbar::mac_titlebar_insets_for(
        cfg!(target_os = "macos"),
        window.is_fullscreen(),
        app.left_sidebar_open,
        m.hide_activity_bar,
    );

    let left_title = if tab == SidebarTab::Files {
        let title = app.configs.vault_title();
        let max_title_w = if insets.sidebar_header_spacer > 0.0 {
            100.0
        } else {
            136.0
        };
        div()
            .id("sidebar_vault_switcher")
            .flex()
            .items_center()
            .gap(px(4.0))
            .min_w_0()
            .max_w(px(max_title_w))
            .px(px(4.0))
            .py(px(2.0))
            .rounded(px(RADIUS_S))
            .cursor_pointer()
            .hover(|s| s.bg(t.hover))
            .child(
                div()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.tx)
                    .truncate()
                    .child(SharedString::from(title)),
            )
            .child(icon("selector", 12.0, t.tx3))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                    let pos = (f32::from(ev.position.x), f32::from(ev.position.y));
                    super::vaults_ui::open_menu(this, pos, window);
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
            .into_any_element()
    } else {
        let label = match tab {
            SidebarTab::Files => String::new(),
            SidebarTab::Search => crate::t!("sidebar-search"),
            SidebarTab::Journal => crate::t!("sidebar-journal"),
            SidebarTab::Memos => crate::t!("sidebar-memos"),
            SidebarTab::Miniflux => crate::t!("sidebar-miniflux"),
            SidebarTab::Bookmarks => String::from("书签"),
        };
        div()
            .min_w_0()
            .px(px(4.0))
            .text_size(px(12.5))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(t.tx)
            .truncate()
            .child(SharedString::from(label))
            .into_any_element()
    };

    let drag_spacer = div()
        .flex_1()
        .min_w(px(8.0))
        .h_full()
        .occlude()
        .window_control_area(WindowControlArea::Drag)
        .when(!cfg!(windows), |d| {
            d.on_mouse_down(MouseButton::Left, super::tabbar::title_click())
        });

    let mut right_actions = div().flex().items_center().flex_none().gap(px(2.0));
    if tab == SidebarTab::Files {
        right_actions = right_actions
            .child(icon_button_sized(
                &t,
                "file-plus",
                IconBtnSize::Small,
                cx.listener(|this, _, _, cx| {
                    this.run_command(AppCommand::NewNote);
                    cx.notify();
                }),
            ))
            .child(icon_button_sized(
                &t,
                "folder-plus",
                IconBtnSize::Small,
                cx.listener(|this, _, _, cx| {
                    files_ui::run(this, files_ui::Command::NewFolder, cx);
                }),
            ));
    }
    right_actions = right_actions.child(icon_button_sized(
        &t,
        "layout-sidebar",
        IconBtnSize::Small,
        cx.listener(|this, _, _, cx| {
            this.left_sidebar_open = false;
            crate::config_store::sync_ui(this);
            cx.notify();
        }),
    ));

    let mut header = div()
        .flex()
        .items_center()
        .flex_none()
        .h(px(HEADER_HEIGHT))
        .px(px(8.0))
        .gap(px(4.0))
        .when(!m.soft_dividers, |d| {
            d.border_b_1().border_color(t.border_subtle)
        });
    if insets.sidebar_header_spacer > 0.0 {
        header = header.child(
            div()
                .flex_none()
                .w(px(insets.sidebar_header_spacer))
                .h_full()
                .occlude()
                .window_control_area(WindowControlArea::Drag)
                .on_mouse_down(MouseButton::Left, super::tabbar::title_click()),
        );
    }
    let header = header
        .child(left_title)
        .child(drag_spacer)
        .child(right_actions);

    let body: AnyElement = match tab {
        SidebarTab::Files => {
            let mut tree = div()
                .id("file_tree")
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(120.0))
                .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                    files_ui::tree_key(this, ev, window, cx);
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, window, cx| {
                        files_ui::focus_tree(this, window, cx);
                    }),
                )
                // Right click on empty space: the root menu. Rows stop the event first.
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                        let pos = (f32::from(ev.position.x), f32::from(ev.position.y));
                        files_ui::open_menu(this, Target::Empty, pos, window);
                        cx.notify();
                    }),
                )
                // Dropped on empty space (rows take their own drops first): the vault root.
                .on_drop(
                    cx.listener(|this, drag: &files_ui::dnd::TreeDrag, window, cx| {
                        files_ui::dnd::drop_into(this, window, drag, "", cx);
                    }),
                );
            tree = if files_ui::has_inline(app) {
                tree.px(px(6.0))
                    .py(px(6.0))
                    .overflow_y_scroll()
                    .children(file_tree(app, cx))
            } else {
                let row_count = cached_flat_rows(app).len();
                let list = gpui::uniform_list(
                    "file_tree_virtual",
                    row_count,
                    cx.processor(|this, range: std::ops::Range<usize>, _window, cx| {
                        let rows = cached_flat_rows(this);
                        let mut items = Vec::with_capacity(range.len());
                        for ix in range {
                            if let Some(row) = rows.get(ix) {
                                items.push(render_flat_tree_row(this, row, cx));
                            }
                        }
                        items
                    }),
                )
                .track_scroll(&app.ext.files.tree_scroll)
                .size_full()
                .px(px(6.0))
                .py(px(6.0));
                tree.overflow_hidden().child(list)
            };
            if let Some(handle) = app.ext.files.tree_focus.as_ref() {
                tree = tree.track_focus(handle);
            }

            let tag_rows = cached_tag_tree_rows(app);
            let tag_section = if tag_rows.len() > 20 {
                let tag_len = tag_rows.len();
                let search_text = tag_search_text(app, cx);
                div()
                    .id("tag_list")
                    .flex()
                    .flex_col()
                    .h(px(TAG_BLOCK_MAX_H))
                    .overflow_hidden()
                    .child(
                        gpui::uniform_list(
                            "tag_list_virtual",
                            tag_len,
                            cx.processor(
                                move |this, range: std::ops::Range<usize>, _window, cx| {
                                    let rows = cached_tag_tree_rows(this);
                                    let mut items = Vec::with_capacity(range.len());
                                    for ix in range {
                                        if let Some(row) = rows.get(ix) {
                                            items.push(render_tag_row(this, row, &search_text, cx));
                                        }
                                    }
                                    items
                                },
                            ),
                        )
                        .track_scroll(&app.ext.files.tag_scroll)
                        .size_full()
                        .px(px(6.0))
                        .pb(px(6.0)),
                    )
            } else {
                div()
                    .id("tag_list")
                    .flex()
                    .flex_col()
                    .max_h(px(TAG_BLOCK_MAX_H))
                    .px(px(6.0))
                    .pb(px(6.0))
                    .overflow_y_scroll()
                    .child(tags(app, cx))
            };

            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .child(tree)
                .child(
                    div()
                        .flex_none()
                        .px(px(10.0))
                        .pt(px(8.0))
                        .pb(px(4.0))
                        .border_t_1()
                        .border_color(t.border_subtle)
                        .text_size(px(11.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.tx3)
                        .child(SharedString::from(crate::t!("sidebar-tags"))),
                )
                .child(div().flex().flex_col().flex_none().child(tag_section))
                .into_any_element()
        }
        SidebarTab::Search => super::search_ui::render_sidebar_panel(app, cx),
        SidebarTab::Journal => super::calendar::render_journal_panel(app, cx),
        SidebarTab::Memos => super::memos_ui::render_sidebar_panel(app, cx).into_any_element(),
        SidebarTab::Miniflux => super::miniflux_ui::render_sidebar_panel(app, cx),
        SidebarTab::Bookmarks => super::ext::bookmarks::render_sidebar_panel(app, cx),
    };

    div()
        .flex()
        .flex_col()
        .w(px(SIDEBAR_WIDTH))
        .flex_none()
        .when(m.floating_sidebar, |d| {
            d.m(px(8.0))
                .mr(px(2.0))
                .rounded(px(crate::theme::RADIUS_L))
                .overflow_hidden()
                .bg(t.panel)
                .border_1()
                .border_color(t.border_subtle)
                .shadow(t.shadow_card())
        })
        .when(!m.floating_sidebar, |d| {
            d.h_full()
                .bg(if m.soft_dividers { t.canvas } else { t.panel })
                .when(!m.soft_dividers, |d2| {
                    d2.border_r_1().border_color(t.border_subtle)
                })
        })
        .font_family(crate::ui::fonts::ui_name())
        .text_size(px(13.0))
        .text_color(t.tx2)
        .child(header)
        .when(m.hide_activity_bar, |d| d.child(minimal_nav_strip(app, cx)))
        .children(super::vaults_ui::missing_banner(app, cx))
        .child(div().flex().flex_col().flex_1().min_h_0().child(body))
}

/// The 24px app logo (`assets/logo/icon-64.png`; its rounded corners are in the PNG alpha).
pub fn logo_mark() -> impl IntoElement {
    img("logo/icon-64.png").size(px(24.0)).flex_none()
}

#[derive(Default)]
pub(crate) struct DirNode {
    dirs: BTreeMap<String, DirNode>,
    files: Vec<(String, usize)>,
}

/// Returns the cached folder/file tree for the current vault state, rebuilding only when
/// `structure_revision` or `root_dir` changes.
fn cached_tree(app: &RustdianApp) -> Rc<DirNode> {
    let rev = app.vault.structure_revision;
    let mut cache = app.ext.files.tree_cache.borrow_mut();
    if let Some((cached_rev, cached_root, tree)) = cache.as_ref()
        && *cached_rev == rev
        && *cached_root == app.vault.root_dir
    {
        return Rc::clone(tree);
    }
    let tree = Rc::new(build_tree(app));
    *cache = Some((rev, app.vault.root_dir.clone(), Rc::clone(&tree)));
    tree
}

/// Builds the folder tree from the folders on disk and the notes' vault-relative paths.
fn build_tree(app: &RustdianApp) -> DirNode {
    let mut root = DirNode::default();
    // Folders first, so that empty ones (no note inside) are shown as well.
    for folder in &app.vault.folders {
        let mut node = &mut root;
        for part in path_parts(folder) {
            node = node.dirs.entry(part.to_string()).or_default();
        }
    }
    for (idx, note) in app.vault.notes.iter().enumerate() {
        let parts = path_parts(&note.path);
        if parts.is_empty() {
            continue;
        }
        let mut node = &mut root;
        for folder in &parts[..parts.len() - 1] {
            node = node.dirs.entry((*folder).to_string()).or_default();
        }
        node.files.push((note.title.clone(), idx));
    }
    for_each_dir_sorted(&mut root);
    root
}

fn for_each_dir_sorted(node: &mut DirNode) {
    node.files.sort_by(|a, b| a.0.cmp(&b.0));
    for child in node.dirs.values_mut() {
        for_each_dir_sorted(child);
    }
}

/// Whether a tree row is in the multi-selection (or is the focused row while nothing is selected).
fn is_row_selected(app: &RustdianApp, path: &str) -> bool {
    let sel = &app.ext.files.selection;
    if sel.is_empty() {
        app.ext.files.selected.as_deref() == Some(path)
    } else {
        sel.contains(path)
    }
}

/// The selection mode of a click from its modifiers: Ctrl toggles, Shift selects the range.
fn click_mode(m: gpui::Modifiers) -> files_ui::selection::ClickMode {
    use files_ui::selection::ClickMode;
    if m.control {
        ClickMode::Toggle
    } else if m.shift {
        ClickMode::Range
    } else {
        ClickMode::Plain
    }
}

/// Pre-flattened visible row of the sidebar file tree for `uniform_list` virtualization.
#[derive(Clone)]
pub(crate) enum FlatTreeRow {
    Folder {
        key: String,
        name: SharedString,
        depth: usize,
        open: bool,
    },
    File {
        path: String,
        title: SharedString,
        idx: usize,
        depth: usize,
        is_daily: bool,
    },
}

fn flatten_tree(
    app: &RustdianApp,
    node: &DirNode,
    prefix: &str,
    depth: usize,
    out: &mut Vec<FlatTreeRow>,
) {
    for (name, child) in &node.dirs {
        let key = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{}/{}", prefix, name)
        };
        let open = app.expanded_folders.contains(&key);
        out.push(FlatTreeRow::Folder {
            key: key.clone(),
            name: SharedString::from(name.clone()),
            depth,
            open,
        });
        if open {
            flatten_tree(app, child, &key, depth + 1, out);
        }
    }
    for (title, idx) in &node.files {
        let idx = *idx;
        let Some(note) = app.vault.notes.get(idx) else {
            continue;
        };
        out.push(FlatTreeRow::File {
            path: note.path.clone(),
            title: SharedString::from(title.clone()),
            idx,
            depth,
            is_daily: app.vault.is_daily_note(note),
        });
    }
}

/// Returns cached visible rows for the file tree, rebuilding only on structure, root, or expansion change.
pub(crate) fn cached_flat_rows(app: &RustdianApp) -> Rc<Vec<FlatTreeRow>> {
    let rev = app.vault.structure_revision;
    let mut cache = app.ext.files.flat_tree_cache.borrow_mut();
    if let Some((cached_rev, cached_root, cached_expanded, rows)) = cache.as_ref()
        && *cached_rev == rev
        && *cached_root == app.vault.root_dir
        && *cached_expanded == app.expanded_folders
    {
        return Rc::clone(rows);
    }
    let tree = cached_tree(app);
    let mut out = Vec::new();
    flatten_tree(app, &tree, "", 0, &mut out);
    let rows = Rc::new(out);
    *cache = Some((
        rev,
        app.vault.root_dir.clone(),
        app.expanded_folders.clone(),
        Rc::clone(&rows),
    ));
    rows
}

/// The rows of the file tree in the order they are shown (expanded folders included). Shift+click
/// and Ctrl+A work in this order.
pub fn visible_rows(app: &RustdianApp) -> Vec<String> {
    cached_flat_rows(app)
        .iter()
        .map(|row| match row {
            FlatTreeRow::Folder { key, .. } => key.clone(),
            FlatTreeRow::File { path, .. } => path.clone(),
        })
        .collect()
}

fn render_flat_tree_row(
    app: &RustdianApp,
    row: &FlatTreeRow,
    cx: &mut Context<RustdianApp>,
) -> AnyElement {
    let t = app.theme;
    match row {
        FlatTreeRow::Folder {
            key,
            name,
            depth,
            open,
        } => {
            let open = *open;
            let selected = is_row_selected(app, key);
            let toggle_key = key.clone();
            let menu_key = key.clone();
            let drag_key = key.clone();
            let drop_key = key.clone();
            let hover_key = key.clone();
            let mut r = div()
                .id(ElementId::Name(SharedString::from(format!("folder:{key}"))))
                .flex()
                .flex_none()
                .items_center()
                .gap(px(ICON_GAP))
                .w_full()
                .h(px(ROW_HEIGHT))
                .pl(px(8.0 + *depth as f32 * 20.0))
                .pr(px(8.0))
                .rounded(px(RADIUS_S))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_color(t.tx2)
                .cursor_pointer()
                .hover(|s| s.bg(t.hover).text_color(t.tx));
            if selected {
                r = r.bg(t.hover).text_color(t.tx);
            }
            r.child(icon(
                if open {
                    "chevron-down"
                } else {
                    "chevron-right"
                },
                13.0,
                t.tx3,
            ))
            .child(icon(
                if open { "folder-open" } else { "folder" },
                ICON_SIZE,
                t.tx3,
            ))
            .child(div().flex_1().min_w_0().truncate().child(name.clone()))
            // A click (not a press) toggles, so a drag from this row does not open it.
            .on_click(cx.listener(move |this, ev: &ClickEvent, window, cx| {
                let mode = click_mode(ev.modifiers());
                files_ui::select_row(this, &toggle_key, mode);
                // Ctrl and Shift clicks only select; a plain click also opens or closes the folder.
                if mode == files_ui::selection::ClickMode::Plain {
                    if let Some(pos) = this.expanded_folders.iter().position(|k| *k == toggle_key) {
                        this.expanded_folders.remove(pos);
                    } else {
                        this.expanded_folders.push(toggle_key.clone());
                    }
                }
                files_ui::focus_tree(this, window, cx);
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    files_ui::context_select(this, &menu_key);
                    let target = Target::Tree {
                        path: menu_key.clone(),
                        is_dir: true,
                    };
                    let pos = (f32::from(ev.position.x), f32::from(ev.position.y));
                    files_ui::open_menu(this, target, pos, window);
                    cx.notify();
                }),
            )
            .on_drag(
                files_ui::dnd::TreeDrag {
                    items: files_ui::drag_items(app, &drag_key, true),
                    path: drag_key,
                    is_dir: true,
                    theme: t,
                },
                files_ui::dnd::preview,
            )
            .drag_over::<files_ui::dnd::TreeDrag>(move |s, _, _, _| s.bg(t.ac_soft))
            .on_drag_move::<files_ui::dnd::TreeDrag>(cx.listener(
                move |this, ev: &DragMoveEvent<files_ui::dnd::TreeDrag>, _, cx| {
                    let inside = ev.bounds.contains(&ev.event.position);
                    files_ui::dnd::hover_folder(this, &hover_key, inside, cx);
                    cx.notify();
                },
            ))
            .on_drop(
                cx.listener(move |this, drag: &files_ui::dnd::TreeDrag, window, cx| {
                    files_ui::dnd::drop_into(this, window, drag, &drop_key, cx);
                }),
            )
            .into_any_element()
        }
        FlatTreeRow::File {
            path,
            title,
            idx,
            depth,
            is_daily,
        } => {
            let idx = *idx;
            let is_active = idx == app.vault.active_note_index;
            let is_selected = is_row_selected(app, path);
            let click_path = path.clone();
            let menu_path = path.clone();
            let mut r = div()
                .id(ElementId::NamedInteger(
                    SharedString::from("file_row"),
                    idx as u64,
                ))
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(ICON_GAP))
                .w_full()
                .h(px(ROW_HEIGHT))
                .pl(px(8.0 + *depth as f32 * 20.0))
                .pr(px(8.0))
                .rounded(px(RADIUS_S))
                .overflow_hidden()
                .whitespace_nowrap()
                .cursor_pointer()
                .text_color(if is_active { t.tx } else { t.tx2 })
                .hover(|s| s.bg(t.hover).text_color(t.tx));
            if is_active {
                r = r.bg(t.ac_soft).font_weight(FontWeight::MEDIUM).child(
                    div()
                        .absolute()
                        .left_0()
                        .top(px(5.0))
                        .w(px(2.5))
                        .h(px(18.0))
                        .rounded_r(px(2.0))
                        .bg(t.ac),
                );
            } else if is_selected {
                r = r.bg(t.hover).text_color(t.tx);
            }
            let icon_name = if *is_daily {
                "calendar-event"
            } else {
                "file-text"
            };
            let icon_color = if is_active { t.ac } else { t.tx3 };
            // A dragged row dropped on a note goes into the note's folder.
            let drop_dir = files_ui::dnd::parent_dir(path).to_string();
            let drag_note = files_ui::dnd::TreeDrag {
                items: files_ui::drag_items(app, path, false),
                path: path.clone(),
                is_dir: false,
                theme: t,
            };
            r.child(icon(icon_name, ICON_SIZE, icon_color))
                .child(div().flex_1().min_w_0().truncate().child(title.clone()))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                        let mode = click_mode(ev.modifiers);
                        files_ui::select_row(this, &click_path, mode);
                        files_ui::focus_tree(this, window, cx);
                        // Ctrl and Shift clicks only select; a plain click opens the note.
                        if mode == files_ui::selection::ClickMode::Plain
                            && let Some(note_idx) = this.note_index(&click_path)
                        {
                            this.open_note_by_index(note_idx);
                        }
                        cx.notify();
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        files_ui::context_select(this, &menu_path);
                        let target = Target::Tree {
                            path: menu_path.clone(),
                            is_dir: false,
                        };
                        let pos = (f32::from(ev.position.x), f32::from(ev.position.y));
                        files_ui::open_menu(this, target, pos, window);
                        cx.notify();
                    }),
                )
                .on_drag(drag_note, files_ui::dnd::preview)
                .on_drop(
                    cx.listener(move |this, drag: &files_ui::dnd::TreeDrag, window, cx| {
                        files_ui::dnd::drop_into(this, window, drag, &drop_dir, cx);
                    }),
                )
                .into_any_element()
        }
    }
}

/// Visible rows of the file tree (used when an inline create/rename row is active).
fn file_tree(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> Vec<AnyElement> {
    let tree = cached_tree(app);
    let mut out = Vec::new();
    // A new note or folder at the root is typed at the top of the tree.
    if let Some((input, error)) = files_ui::inline_in_dir(app, "") {
        out.push(inline_row(app, 0, "file-text", input, error, cx));
    }
    walk(app, &tree, "", 0, cx, &mut out);
    out
}

/// The input row shown in place of a tree row (new note, new folder, rename), with the red hint
/// under it when the name is not allowed.
fn inline_row(
    app: &RustdianApp,
    depth: usize,
    icon_name: &str,
    input: Entity<LineInput>,
    error: Option<String>,
    cx: &mut Context<RustdianApp>,
) -> AnyElement {
    let t = app.theme;
    let mut col = div()
        .flex()
        .flex_col()
        .flex_none()
        .pl(px(8.0 + depth as f32 * 20.0))
        .pr(px(8.0))
        .py(px(2.0))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
        .on_mouse_down_out(cx.listener(|this, _: &MouseDownEvent, _window, cx| {
            files_ui::commit_inline_on_outside_click(this, cx);
        }))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(ICON_GAP))
                .child(icon(icon_name, ICON_SIZE, t.tx3))
                .child(div().flex_1().min_w_0().child(input)),
        );
    if let Some(message) = error {
        col = col.child(
            div()
                .pl(px(25.0))
                .pt(px(2.0))
                .text_size(px(11.5))
                .text_color(t.danger)
                .child(SharedString::from(message)),
        );
    }
    col.into_any_element()
}

fn walk(
    app: &RustdianApp,
    node: &DirNode,
    prefix: &str,
    depth: usize,
    cx: &mut Context<RustdianApp>,
    out: &mut Vec<AnyElement>,
) {
    for (name, child) in &node.dirs {
        let key = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{}/{}", prefix, name)
        };
        let open = app.expanded_folders.contains(&key);
        if let Some((input, error)) = files_ui::inline_renaming(app, &key) {
            out.push(inline_row(
                app,
                depth,
                if open { "folder-open" } else { "folder" },
                input,
                error,
                cx,
            ));
        } else {
            out.push(render_flat_tree_row(
                app,
                &FlatTreeRow::Folder {
                    key: key.clone(),
                    name: SharedString::from(name.clone()),
                    depth,
                    open,
                },
                cx,
            ));
        }
        if open {
            // A new note or folder created in this folder is typed right below its row.
            if let Some((input, error)) = files_ui::inline_in_dir(app, &key) {
                out.push(inline_row(app, depth + 1, "file-text", input, error, cx));
            }
            walk(app, child, &key, depth + 1, cx, out);
        }
    }

    for (title, idx) in &node.files {
        let idx = *idx;
        let Some(note) = app.vault.notes.get(idx) else {
            continue;
        };
        let note_path = note.path.clone();
        if let Some((input, error)) = files_ui::inline_renaming(app, &note_path) {
            out.push(inline_row(app, depth, "file-text", input, error, cx));
            continue;
        }
        out.push(render_flat_tree_row(
            app,
            &FlatTreeRow::File {
                path: note_path,
                title: SharedString::from(title.clone()),
                idx,
                depth,
                is_daily: app.vault.is_daily_note(note),
            },
            cx,
        ));
    }
}

/// Returns cached sorted `(tag, count)` pairs for the vault, rebuilding only when `#tags` or structure change.
pub(crate) fn cached_tag_counts(app: &RustdianApp) -> Rc<Vec<(String, usize)>> {
    let rev = app.vault.tags_revision;
    let mut cache = app.ext.files.tags_cache.borrow_mut();
    if let Some((cached_rev, cached_root, counts)) = cache.as_ref()
        && *cached_rev == rev
        && *cached_root == app.vault.root_dir
    {
        return Rc::clone(counts);
    }
    let mut map: BTreeMap<String, usize> = BTreeMap::new();
    for note in &app.vault.notes {
        for tag in &note.tags {
            *map.entry(tag.clone()).or_default() += 1;
        }
    }
    let counts: Rc<Vec<(String, usize)>> = Rc::new(map.into_iter().collect());
    *cache = Some((rev, app.vault.root_dir.clone(), Rc::clone(&counts)));
    counts
}

/// Visible row of the nested sidebar tag tree (`#work/project/a`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TagTreeRow {
    pub full_tag: String,
    pub label: String,
    pub depth: usize,
    pub count: usize,
    pub has_children: bool,
    pub expanded: bool,
}

#[derive(Default)]
struct TagTreeNode {
    notes: std::collections::HashSet<usize>,
    children: BTreeMap<String, TagTreeNode>,
}

/// Builds flattened visible rows for nested slash-delimited tags (`#a/b/c`), deduplicating note
/// counts on parent nodes.
pub(crate) fn build_tag_tree_rows(note_tags: &[&[String]], expanded: &[String]) -> Vec<TagTreeRow> {
    let mut root = TagTreeNode::default();
    for (note_idx, tags) in note_tags.iter().enumerate() {
        for raw_tag in *tags {
            let trimmed = raw_tag.trim().trim_start_matches('#').trim_matches('/');
            if trimmed.is_empty() {
                continue;
            }
            let mut cur = &mut root;
            for seg in trimmed.split('/').filter(|s| !s.is_empty()) {
                cur = cur.children.entry(seg.to_owned()).or_default();
                cur.notes.insert(note_idx);
            }
        }
    }
    let mut out = Vec::new();
    flatten_tag_tree(&root, "", 0, expanded, &mut out);
    out
}

fn flatten_tag_tree(
    node: &TagTreeNode,
    prefix: &str,
    depth: usize,
    expanded: &[String],
    out: &mut Vec<TagTreeRow>,
) {
    for (seg, child) in &node.children {
        let full_tag = if prefix.is_empty() {
            seg.clone()
        } else {
            format!("{prefix}/{seg}")
        };
        let has_children = !child.children.is_empty();
        let is_expanded = has_children && expanded.iter().any(|t| t == &full_tag);
        out.push(TagTreeRow {
            full_tag: full_tag.clone(),
            label: seg.clone(),
            depth,
            count: child.notes.len(),
            has_children,
            expanded: is_expanded,
        });
        if is_expanded {
            flatten_tag_tree(child, &full_tag, depth + 1, expanded, out);
        }
    }
}

/// Returns cached visible nested tag tree rows.
pub(crate) fn cached_tag_tree_rows(app: &RustdianApp) -> Rc<Vec<TagTreeRow>> {
    let rev = app.vault.tags_revision;
    let expanded = &app.ext.files.expanded_tags;
    let mut cache = app.ext.files.tag_tree_cache.borrow_mut();
    if let Some((cached_rev, cached_root, cached_expanded, rows)) = cache.as_ref()
        && *cached_rev == rev
        && *cached_root == app.vault.root_dir
        && cached_expanded == expanded
    {
        return Rc::clone(rows);
    }
    let note_tags: Vec<&[String]> = app.vault.notes.iter().map(|n| n.tags.as_slice()).collect();
    let rows = Rc::new(build_tag_tree_rows(&note_tags, expanded));
    *cache = Some((
        rev,
        app.vault.root_dir.clone(),
        expanded.clone(),
        Rc::clone(&rows),
    ));
    rows
}

fn tag_search_text(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> String {
    let search_open = (app.left_sidebar_open && app.sidebar_tab == SidebarTab::Search)
        || app.ext.search.panel.open;
    if search_open {
        super::search_ui::query_text(app, cx)
    } else {
        String::new()
    }
}

fn render_tag_row(
    app: &RustdianApp,
    item: &TagTreeRow,
    search_text: &str,
    cx: &mut Context<RustdianApp>,
) -> AnyElement {
    let t = app.theme;
    let name = &item.full_tag;
    let is_active = query_has_tag(search_text, name);
    let click_name = name.clone();
    let toggle_name = name.clone();
    let display_name = item.label.clone();
    let indent = 6.0 + (item.depth as f32) * 12.0;
    let mut row = div()
        .id(ElementId::Name(SharedString::from(format!("tag:{name}"))))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(4.0))
        .w_full()
        .h(px(ROW_HEIGHT))
        .pl(px(indent))
        .pr(px(8.0))
        .rounded(px(RADIUS_S))
        .overflow_hidden()
        .cursor_pointer()
        .text_color(t.tx2)
        .hover(|s| s.bg(t.hover).text_color(t.tx));
    if is_active {
        row = row
            .bg(t.ac_soft)
            .text_color(t.ac)
            .font_weight(FontWeight::MEDIUM);
    }
    let chevron = if item.has_children {
        div()
            .id(ElementId::Name(SharedString::from(format!(
                "tag-toggle:{name}"
            ))))
            .w(px(14.0))
            .h(px(18.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(RADIUS_S))
            .hover(|s| s.bg(t.hover))
            .child(icon(
                if item.expanded {
                    "chevron-down"
                } else {
                    "chevron-right"
                },
                12.0,
                t.tx3,
            ))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(pos) = this
                        .ext
                        .files
                        .expanded_tags
                        .iter()
                        .position(|t| t == &toggle_name)
                    {
                        this.ext.files.expanded_tags.remove(pos);
                    } else {
                        this.ext.files.expanded_tags.push(toggle_name.clone());
                    }
                    cx.notify();
                }),
            )
            .into_any_element()
    } else {
        div().w(px(14.0)).flex_none().into_any_element()
    };

    row.child(chevron)
        .child(
            div()
                .w(px(12.0))
                .text_center()
                .text_color(t.ac)
                .font_weight(FontWeight::MEDIUM)
                .child("#"),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(SharedString::from(display_name)),
        )
        .child(
            div()
                .flex_none()
                .px(px(6.0))
                .py(px(1.0))
                .rounded_full()
                .bg(if is_active { t.elevated } else { t.input_bg })
                .text_size(px(10.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if is_active { t.ac } else { t.tx3 })
                .child(format!("{}", item.count)),
        )
        // A click searches `tag:<name>`; Ctrl+click adds the tag to the search.
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                tag_clicked(this, &click_name, ev.modifiers.control, cx);
            }),
        )
        .into_any_element()
}

/// 标签 section: nested tag tree with deduplicated note counts.
fn tags(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> impl IntoElement + use<> {
    let rows = cached_tag_tree_rows(app);
    // The active tags are those of the search text (sidebar search tab or modal search).
    let search_text = tag_search_text(app, cx);
    let mut list = div().flex().flex_col().flex_none();
    for row in rows.iter() {
        list = list.child(render_tag_row(app, row, &search_text, cx));
    }
    list
}

/// Runs the search for a clicked tag inside the modular Search sidebar tab. Ctrl+click adds the tag.
fn tag_clicked(app: &mut RustdianApp, name: &str, extend: bool, cx: &mut Context<RustdianApp>) {
    let open = (app.left_sidebar_open && app.sidebar_tab == SidebarTab::Search)
        || app.ext.search.panel.open;
    let current = if extend && open {
        super::search_ui::query_text(app, cx)
    } else {
        String::new()
    };
    let query = tag_query_text(&current, name, extend && open);
    app.viewport_mode = ViewportMode::Editor;
    app.sidebar_tab = SidebarTab::Search;
    app.left_sidebar_open = true;
    crate::config_store::sync_ui(app);
    super::search_ui::set_sidebar_query(app, &query, cx);
    cx.notify();
}

/// The search text after a tag click. A plain click searches only the tag. Ctrl+click appends the
/// tag to the text the user has typed; a tag that is already in the text is not added twice.
fn tag_query_text(current: &str, name: &str, extend: bool) -> String {
    let token = format!("tag:{name}");
    let current = current.trim();
    if !extend || current.is_empty() {
        return token;
    }
    if query_has_tag(current, name) {
        return current.to_string();
    }
    format!("{current} {token}")
}

/// Whether the search text has the token `tag:<name>` (a negated `-tag:` does not count).
fn query_has_tag(text: &str, name: &str) -> bool {
    let token = format!("tag:{name}");
    text.split_whitespace().any(|t| t == token)
}

/// Helper used by the folder expansion default: the folder key of a note path.
pub fn default_expanded(path: &str) -> Vec<String> {
    let key = folder_key(path);
    if key.is_empty() {
        Vec::new()
    } else {
        let parts: Vec<&str> = key.split('/').collect();
        (1..=parts.len()).map(|n| parts[..n].join("/")).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{query_has_tag, tag_query_text};

    #[test]
    fn plain_click_searches_only_the_tag() {
        assert_eq!(tag_query_text("rust 笔记", "c", false), "tag:c");
        assert_eq!(tag_query_text("", "c", false), "tag:c");
    }

    #[test]
    fn ctrl_click_appends_to_the_typed_text() {
        assert_eq!(tag_query_text("沉积 岩", "b", true), "沉积 岩 tag:b");
        assert_eq!(tag_query_text("  ", "b", true), "tag:b");
    }

    #[test]
    fn ctrl_click_does_not_repeat_a_tag() {
        assert_eq!(tag_query_text("tag:a 沉积", "a", true), "tag:a 沉积");
        assert!(!query_has_tag("-tag:a", "a"));
        assert!(query_has_tag("x tag:a", "a"));
    }

    #[test]
    fn nested_tag_tree_deduplicates_parent_counts_and_expands() {
        let n1 = vec!["work/rust".to_string(), "work/gpui".to_string()];
        let n2 = vec!["work/rust/tui".to_string(), "life".to_string()];
        let notes: Vec<&[String]> = vec![&n1, &n2];

        let collapsed = super::build_tag_tree_rows(&notes, &[]);
        assert_eq!(collapsed.len(), 2);
        assert_eq!(collapsed[0].full_tag, "life");
        assert_eq!(collapsed[0].count, 1);
        assert!(!collapsed[0].has_children);
        assert_eq!(collapsed[1].full_tag, "work");
        assert_eq!(collapsed[1].count, 2);
        assert!(collapsed[1].has_children);
        assert!(!collapsed[1].expanded);

        let expanded = super::build_tag_tree_rows(&notes, &["work".into(), "work/rust".into()]);
        let tags: Vec<(&str, usize, usize)> = expanded
            .iter()
            .map(|r| (r.full_tag.as_str(), r.depth, r.count))
            .collect();
        assert_eq!(
            tags,
            vec![
                ("life", 0, 1),
                ("work", 0, 2),
                ("work/gpui", 1, 1),
                ("work/rust", 1, 2),
                ("work/rust/tui", 2, 1),
            ]
        );
    }

    #[test]
    fn theme_popover_anchors_cleanly_and_tracks_active_and_standby_prefs() {
        use super::{
            ACTIVITY_BAR_WIDTH, AppearanceMode, THEME_POPOVER_H, ThemeKind, theme_popover_rect,
            theme_row_state,
        };

        let (rx, ry) = theme_popover_rect(true, (20.0, 740.0), (1280.0, 800.0));
        assert_eq!(rx, ACTIVITY_BAR_WIDTH + 8.0);
        assert_eq!(ry, 800.0 - THEME_POPOVER_H - 12.0);

        let (mx, my) = theme_popover_rect(false, (120.0, 40.0), (1280.0, 800.0));
        assert_eq!(mx, 120.0);
        assert_eq!(my, 62.0);

        assert_eq!(
            theme_row_state(
                AppearanceMode::System,
                ThemeKind::Moss,
                ThemeKind::Paper,
                ThemeKind::Moss,
                ThemeKind::Moss
            ),
            (true, false)
        );
        assert_eq!(
            theme_row_state(
                AppearanceMode::System,
                ThemeKind::Moss,
                ThemeKind::Paper,
                ThemeKind::Moss,
                ThemeKind::Paper
            ),
            (false, true)
        );
        assert_eq!(
            theme_row_state(
                AppearanceMode::System,
                ThemeKind::Moss,
                ThemeKind::Paper,
                ThemeKind::Moss,
                ThemeKind::Fog
            ),
            (false, false)
        );
        assert_eq!(
            theme_row_state(
                AppearanceMode::Dark,
                ThemeKind::Ink,
                ThemeKind::Paper,
                ThemeKind::Ink,
                ThemeKind::Paper
            ),
            (false, false)
        );
    }
}
