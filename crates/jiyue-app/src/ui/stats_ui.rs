//! Vault writing statistics heatmap, health diagnostics, on-this-day memories, and random walk.

use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use gpui::{
    AnyElement, Context, Div, FontWeight, IntoElement, MouseButton, Rgba, ScrollHandle,
    SharedString, div, prelude::*, px,
};
use jiyue_core::daily::{self, Date};
use jiyue_core::stats::{
    self, BrokenLink, HeatmapDay, NoteStatRow, OnThisDayEntry, VaultStatsSnapshot, pick_random_note,
};

use crate::theme::{ActiveTheme, RADIUS_L};
use crate::ui::attach_ui;
use crate::ui::ext::{ExtCommand, ToastKind};
use crate::ui::icons::icon;
use crate::ui::sidebar::SidebarTab;
use crate::ui::widgets::controls::{
    BadgeKind, ButtonKind, ButtonSize, action_chip, badge, button_sized, empty_state,
    icon_badge_box, progress_bar, segmented,
};
use crate::ui::widgets::overlay;
use crate::{RustdianApp, ViewportMode};

/// Secondary content tab inside the statistics dashboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Overview,
    Health,
}

/// Commands handled by the statistics module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Open,
    Refresh,
    RandomNote,
}

/// UI state stored on `ExtState::stats`.
#[derive(Default)]
pub struct State {
    pub tab: Tab,
    pub snapshot: Option<VaultStatsSnapshot>,
    pub scroll: ScrollHandle,
}

/// Clears the cached snapshot so the next open recomputes fresh metrics.
pub fn invalidate(app: &mut RustdianApp) {
    app.ext.stats.snapshot = None;
}

/// Dispatches a statistics command (`Open`, `Refresh`, or `RandomNote`).
pub fn run(app: &mut RustdianApp, cmd: Command, cx: &mut Context<RustdianApp>) {
    match cmd {
        Command::Open => {
            app.viewport_mode = ViewportMode::Stats;
            if app.ext.stats.snapshot.is_none() {
                let today = Date::today();
                app.ext.stats.snapshot = Some(VaultStatsSnapshot::compute(&app.vault, today));
            }
            cx.notify();
        }
        Command::Refresh => {
            let today = Date::today();
            app.ext.stats.snapshot = Some(VaultStatsSnapshot::compute(&app.vault, today));
            cx.notify();
        }
        Command::RandomNote => {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(0);
            let seed = nanos ^ app.vault.revision.rotate_left(17);
            match pick_random_note(&app.vault, app.active_path(), seed) {
                Some(path) => open_note_by_path(app, &path),
                None => app.toast(ToastKind::Info, crate::t!("stats-random-empty")),
            }
            cx.notify();
        }
    }
}

fn open_note_by_path(app: &mut RustdianApp, path: &str) {
    if let Some(idx) = app.vault.notes.iter().position(|n| n.path == path) {
        app.ext.files.selected = Some(path.to_string());
        app.open_note_by_index(idx);
    } else {
        app.toast(ToastKind::Warn, crate::t!("stats-note-missing"));
    }
}

fn open_tag_search(app: &mut RustdianApp, tag: &str, cx: &mut Context<RustdianApp>) {
    let query = format!("tag:{tag}");
    app.viewport_mode = ViewportMode::Editor;
    app.sidebar_tab = SidebarTab::Search;
    app.left_sidebar_open = true;
    crate::config_store::sync_ui(app);
    crate::ui::search_ui::set_sidebar_query(app, &query, cx);
    cx.notify();
}

fn create_missing_note(app: &mut RustdianApp, target: &str, cx: &mut Context<RustdianApp>) {
    let result = if target.contains('/') || target.contains('\\') {
        app.vault.create_link_note_at(target)
    } else {
        app.vault
            .create_link_note(target)
            .or_else(|_| app.vault.create_link_note_at(target))
    };
    match result {
        Ok(idx) => {
            app.ext.stats.snapshot = Some(VaultStatsSnapshot::compute(&app.vault, Date::today()));
            app.open_note_by_index(idx);
            app.pending_new_note = true;
        }
        Err(_) => {
            app.toast(
                ToastKind::Warn,
                crate::t!("stats-create-failed", target = target),
            );
        }
    }
    cx.notify();
}

fn format_number(n: usize) -> String {
    let s = n.to_string();
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(b as char);
    }
    out
}

fn format_modified_day(ms: u64) -> String {
    if ms == 0 {
        return "-".to_string();
    }
    daily::format_date(stats::unix_ms_to_local_date(ms), "YYYY-MM-DD")
}

fn heatmap_color(t: &ActiveTheme, level: u8) -> Rgba {
    match level {
        0 => t.input_bg,
        1 => ActiveTheme::with_alpha(t.ac, 0.22),
        2 => ActiveTheme::with_alpha(t.ac, 0.45),
        3 => ActiveTheme::with_alpha(t.ac, 0.70),
        _ => ActiveTheme::with_alpha(t.ac, 0.95),
    }
}

/// Renders the full-viewport writing statistics and vault health dashboard (`ViewportMode::Stats`).
pub fn render_view(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> impl IntoElement + use<> {
    let t = app.theme;
    let today = Date::today();
    let active_tab = app.ext.stats.tab;
    let snap = app.ext.stats.snapshot.as_ref();

    let subtitle = match snap {
        Some(s) => crate::t!(
            "stats-subtitle",
            notes = format_number(s.note_count),
            words = format_number(s.total_words)
        ),
        None => crate::t!("stats-subtitle-empty"),
    };

    let header = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .h(px(46.0))
        .px(px(18.0))
        .bg(t.surface)
        .border_b_1()
        .border_color(t.border_subtle)
        .font_family(crate::ui::fonts::ui_name())
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .min_w_0()
                .child(icon_badge_box(&t, "calendar", BadgeKind::Accent, 26.0))
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap(px(10.0))
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(14.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.tx)
                                .whitespace_nowrap()
                                .child(SharedString::from(crate::t!("stats-title"))),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(t.tx3)
                                .truncate()
                                .child(SharedString::from(subtitle)),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(6.0))
                .child(button_sized(
                    &t,
                    &crate::t!("stats-action-refresh"),
                    ButtonKind::Secondary,
                    ButtonSize::Small,
                    Some("refresh"),
                    cx.listener(|this, _, _, cx| {
                        run(this, Command::Refresh, cx);
                    }),
                ))
                .child(button_sized(
                    &t,
                    &crate::t!("stats-action-random"),
                    ButtonKind::Secondary,
                    ButtonSize::Small,
                    Some("sparkles"),
                    cx.listener(|this, _, _, cx| {
                        run(this, Command::RandomNote, cx);
                    }),
                ))
                .child(button_sized(
                    &t,
                    &crate::t!("stats-action-back"),
                    ButtonKind::Ghost,
                    ButtonSize::Small,
                    Some("chevron-left"),
                    cx.listener(|this, _, _, cx| {
                        this.viewport_mode = ViewportMode::Editor;
                        cx.notify();
                    }),
                )),
        );

    let mut content = div()
        .w_full()
        .max_w(px(1080.0))
        .mx_auto()
        .px(px(24.0))
        .py(px(20.0))
        .flex()
        .flex_col()
        .gap(px(16.0))
        .font_family(crate::ui::fonts::ui_name());

    if let Some(s) = snap {
        content = content
            .child(render_kpi_row(&t, s))
            .child(render_heatmap_card(&t, s, today))
            .child(render_tab_bar(&t, active_tab, s, cx));
        content = match active_tab {
            Tab::Overview => content.child(render_overview_tab(&t, s, cx)),
            Tab::Health => content.child(render_health_tab(&t, s, cx)),
        };
    } else {
        content = content.child(
            div()
                .w_full()
                .rounded(px(RADIUS_L))
                .border_1()
                .border_color(t.border_subtle)
                .bg(t.elevated)
                .py(px(32.0))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(12.0))
                .child(empty_state(
                    &t,
                    "calendar",
                    &crate::t!("stats-empty-title-state"),
                    &crate::t!("stats-empty-desc-state"),
                ))
                .child(button_sized(
                    &t,
                    &crate::t!("stats-action-compute"),
                    ButtonKind::Primary,
                    ButtonSize::Medium,
                    Some("refresh"),
                    cx.listener(|this, _, _, cx| {
                        run(this, Command::Refresh, cx);
                    }),
                )),
        );
    }

    div()
        .flex()
        .flex_col()
        .size_full()
        .bg(t.canvas)
        .child(header)
        .child(
            div()
                .id("stats-main-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&app.ext.stats.scroll)
                .child(content),
        )
}

fn kpi_card(
    t: &ActiveTheme,
    icon_name: &str,
    icon_kind: BadgeKind,
    label: String,
    value: String,
    sub: String,
    extra: Option<AnyElement>,
) -> Div {
    let mut card = div()
        .flex()
        .flex_1()
        .min_w(px(180.0))
        .flex_col()
        .gap(px(8.0))
        .p(px(15.0))
        .rounded(px(RADIUS_L))
        .border_1()
        .border_color(t.border_subtle)
        .bg(t.elevated)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.tx2)
                        .child(SharedString::from(label)),
                )
                .child(icon_badge_box(t, icon_name, icon_kind, 24.0)),
        )
        .child(
            div()
                .text_size(px(24.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.tx)
                .child(SharedString::from(value)),
        );
    if let Some(el) = extra {
        card = card.child(el);
    }
    card.child(
        div()
            .text_size(px(11.5))
            .text_color(t.tx3)
            .child(SharedString::from(sub)),
    )
}

fn render_kpi_row(t: &ActiveTheme, s: &VaultStatsSnapshot) -> Div {
    let todo_ratio = if s.todo_total > 0 {
        s.todo_done as f32 / s.todo_total as f32
    } else {
        0.0
    };
    let todo_pct = if s.todo_total > 0 {
        format!("{}%", (todo_ratio * 100.0).round() as usize)
    } else {
        "-".to_string()
    };

    div()
        .flex()
        .flex_wrap()
        .gap(px(12.0))
        .w_full()
        .child(kpi_card(
            t,
            "file-text",
            BadgeKind::Accent,
            crate::t!("stats-kpi-notes"),
            format_number(s.note_count),
            crate::t!("stats-kpi-notes-sub", days = s.week_active_days),
            None,
        ))
        .child(kpi_card(
            t,
            "text-size",
            BadgeKind::Neutral,
            crate::t!("stats-kpi-words"),
            format_number(s.total_words),
            crate::t!(
                "stats-kpi-words-sub",
                cjk = format_number(s.total_cjk),
                latin = format_number(s.total_latin)
            ),
            None,
        ))
        .child(kpi_card(
            t,
            "bolt",
            if s.current_streak > 0 {
                BadgeKind::Ok
            } else {
                BadgeKind::Neutral
            },
            crate::t!("stats-kpi-streak"),
            crate::t!("stats-kpi-streak-value", days = s.current_streak),
            crate::t!(
                "stats-kpi-streak-sub",
                longest = s.longest_streak,
                today = format_number(s.today_words)
            ),
            None,
        ))
        .child(kpi_card(
            t,
            "checkbox",
            if s.todo_total > 0 && s.todo_done == s.todo_total {
                BadgeKind::Ok
            } else {
                BadgeKind::Accent
            },
            crate::t!("stats-kpi-todo"),
            todo_pct,
            crate::t!(
                "stats-kpi-todo-sub",
                done = s.todo_done,
                total = s.todo_total
            ),
            Some(progress_bar(t, todo_ratio).into_any_element()),
        ))
}

fn render_heatmap_card(t: &ActiveTheme, s: &VaultStatsSnapshot, today: Date) -> Div {
    let cell_sz = 12.0;
    let gap = 3.0;
    let cols = s.heatmap.len() / 7;

    let mut legend = div().flex().flex_none().items_center().gap(px(4.0)).child(
        div()
            .text_size(px(11.0))
            .text_color(t.tx3)
            .child(SharedString::from(crate::t!("stats-heatmap-less"))),
    );
    for lv in 0..=4u8 {
        let mut sq = div()
            .size(px(10.0))
            .rounded(px(2.5))
            .bg(heatmap_color(t, lv));
        if lv == 0 {
            sq = sq.border_1().border_color(t.border_subtle);
        }
        legend = legend.child(sq);
    }
    legend = legend.child(
        div()
            .text_size(px(11.0))
            .text_color(t.tx3)
            .child(SharedString::from(crate::t!("stats-heatmap-more"))),
    );

    let month_summary = crate::t!(
        "stats-heatmap-summary",
        week_words = format_number(s.week_words),
        month_words = format_number(s.month_words),
        month_days = s.month_active_days
    );

    let weekday_col = div()
        .flex()
        .flex_none()
        .flex_col()
        .gap(px(gap))
        .pt(px(17.0))
        .pr(px(4.0))
        .child(weekday_slot(t, Some(&crate::t!("stats-weekday-mon"))))
        .child(weekday_slot(t, None))
        .child(weekday_slot(t, Some(&crate::t!("stats-weekday-wed"))))
        .child(weekday_slot(t, None))
        .child(weekday_slot(t, Some(&crate::t!("stats-weekday-fri"))))
        .child(weekday_slot(t, None))
        .child(weekday_slot(t, None));

    let mut month_row = div().flex().flex_none().gap(px(gap)).h(px(14.0));
    let mut grid_cols = div().flex().flex_none().gap(px(gap));
    let mut last_month = 0u32;
    let mut last_label_col: Option<usize> = None;

    for col in 0..cols {
        let base = col * 7;
        let slice = &s.heatmap[base..base + 7];
        let label_month = slice
            .iter()
            .find(|d| d.date.day == 1)
            .map(|d| d.date.month)
            .or_else(|| (col == 0).then_some(slice[0].date.month));
        let enough_gap = last_label_col.is_none_or(|prev| col >= prev + 3);
        let m_text = match label_month {
            Some(m) if m != last_month && enough_gap => {
                last_month = m;
                last_label_col = Some(col);
                crate::t!("stats-month-short", month = m)
            }
            _ => String::new(),
        };
        month_row = month_row.child(
            div()
                .w(px(cell_sz))
                .flex_none()
                .whitespace_nowrap()
                .text_size(px(10.0))
                .text_color(t.tx3)
                .child(SharedString::from(m_text)),
        );

        let mut col_div = div().flex().flex_none().flex_col().gap(px(gap));
        for (row, day) in slice.iter().enumerate() {
            let cell_idx = base + row;
            col_div = col_div.child(render_heatmap_cell(t, day, today, cell_idx, cell_sz));
        }
        grid_cols = grid_cols.child(col_div);
    }

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .w_full()
        .p(px(16.0))
        .rounded(px(RADIUS_L))
        .border_1()
        .border_color(t.border_subtle)
        .bg(t.elevated)
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(icon("calendar", 14.0, t.ac))
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.tx)
                                .child(SharedString::from(crate::t!("stats-heatmap-title"))),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(t.tx3)
                                .child(SharedString::from(month_summary)),
                        ),
                )
                .child(legend),
        )
        .child(
            div()
                .id("stats-heatmap-scroll")
                .w_full()
                .overflow_x_scroll()
                .pb(px(4.0))
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_start()
                        .gap(px(4.0))
                        .child(weekday_col)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(3.0))
                                .child(month_row)
                                .child(grid_cols),
                        ),
                ),
        )
}

fn weekday_slot(t: &ActiveTheme, label: Option<&str>) -> Div {
    let mut d = div()
        .h(px(12.0))
        .flex()
        .items_center()
        .text_size(px(10.0))
        .text_color(t.tx3);
    if let Some(txt) = label {
        d = d.child(SharedString::from(txt.to_string()));
    }
    d
}

fn render_heatmap_cell(
    t: &ActiveTheme,
    day: &HeatmapDay,
    today: Date,
    idx: usize,
    size: f32,
) -> AnyElement {
    if day.date > today {
        return div().size(px(size)).flex_none().into_any_element();
    }
    let date_str = daily::format_date(day.date, "YYYY-MM-DD");
    let tip = if day.notes == 0 && day.words == 0 {
        crate::t!("stats-heatmap-tip-empty", date = date_str)
    } else {
        crate::t!(
            "stats-heatmap-tip",
            date = date_str,
            notes = day.notes,
            words = format_number(day.words)
        )
    };
    let is_today = day.date == today;
    let border_col = if is_today { t.ac } else { t.border_subtle };
    let show_border = day.level == 0 || is_today;

    let mut cell = div()
        .id(("stats-hm-cell", idx))
        .size(px(size))
        .flex_none()
        .rounded(px(2.5))
        .bg(heatmap_color(t, day.level))
        .tooltip(overlay::tooltip(*t, tip));
    if show_border {
        cell = cell.border_1().border_color(border_col);
    }
    cell.into_any_element()
}

fn render_tab_bar(
    t: &ActiveTheme,
    active_tab: Tab,
    s: &VaultStatsSnapshot,
    cx: &mut Context<RustdianApp>,
) -> Div {
    let selected = match active_tab {
        Tab::Overview => 0,
        Tab::Health => 1,
    };
    let options = [
        crate::t!("stats-tab-overview"),
        crate::t!("stats-tab-health"),
    ];
    let pick = Rc::new(cx.listener(|this, idx: &usize, _, cx| {
        this.ext.stats.tab = if *idx == 1 {
            Tab::Health
        } else {
            Tab::Overview
        };
        cx.notify();
    }));

    let issue_count = s.broken_links.len() + s.orphan_notes.len() + s.empty_notes.len();
    let health_badge = if issue_count == 0 {
        badge(t, &crate::t!("stats-health-clean"), BadgeKind::Ok)
    } else {
        badge(
            t,
            &crate::t!("stats-health-issues-badge", count = issue_count),
            if s.broken_links.is_empty() {
                BadgeKind::Warn
            } else {
                BadgeKind::Danger
            },
        )
    };

    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .w_full()
        .child(segmented(t, &options, selected, pick))
        .child(health_badge)
}

fn card_shell(
    t: &ActiveTheme,
    icon_name: &str,
    title: String,
    trailing: Option<AnyElement>,
) -> Div {
    let mut head = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .px(px(16.0))
        .py(px(11.0))
        .bg(t.table_header_bg())
        .border_b_1()
        .border_color(t.border_subtle)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(7.0))
                .child(icon(icon_name, 14.0, t.ac))
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.tx)
                        .child(SharedString::from(title)),
                ),
        );
    if let Some(el) = trailing {
        head = head.child(el);
    }
    div()
        .flex()
        .flex_col()
        .w_full()
        .rounded(px(RADIUS_L))
        .border_1()
        .border_color(t.border_subtle)
        .bg(t.elevated)
        .overflow_hidden()
        .child(head)
}

fn render_overview_tab(
    t: &ActiveTheme,
    s: &VaultStatsSnapshot,
    cx: &mut Context<RustdianApp>,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .w_full()
        .child(render_on_this_day_card(t, &s.on_this_day, cx))
        .child(render_tags_card(t, &s.tag_counts, cx))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(14.0))
                .w_full()
                .child(div().flex_1().min_w(px(320.0)).child(render_note_rank_card(
                    t,
                    "book-2",
                    crate::t!("stats-longest-title"),
                    &s.longest_notes,
                    false,
                    "stats-long",
                    cx,
                )))
                .child(div().flex_1().min_w(px(320.0)).child(render_note_rank_card(
                    t,
                    "clock",
                    crate::t!("stats-recent-title"),
                    &s.recent_notes,
                    true,
                    "stats-recent",
                    cx,
                ))),
        )
}

fn render_on_this_day_card(
    t: &ActiveTheme,
    entries: &[OnThisDayEntry],
    cx: &mut Context<RustdianApp>,
) -> Div {
    let mut card = card_shell(
        t,
        "calendar-event",
        crate::t!("stats-otd-title"),
        (!entries.is_empty()).then(|| {
            badge(
                t,
                &crate::t!("stats-count-items", count = entries.len()),
                BadgeKind::Accent,
            )
            .into_any_element()
        }),
    );

    if entries.is_empty() {
        return card.child(empty_state(
            t,
            "calendar",
            &crate::t!("stats-otd-empty-title"),
            &crate::t!("stats-otd-empty-desc"),
        ));
    }

    let mut list = div().flex().flex_col();
    for (idx, item) in entries.iter().enumerate() {
        let path = item.path.clone();
        let row_bg = if idx % 2 == 1 {
            t.table_zebra_bg()
        } else {
            gpui::transparent_black().into()
        };
        list = list.child(
            div()
                .id(("stats-otd-row", idx))
                .flex()
                .items_start()
                .gap(px(12.0))
                .px(px(16.0))
                .py(px(11.0))
                .bg(row_bg)
                .when(idx > 0, |d| d.border_t_1().border_color(t.border_subtle))
                .cursor_pointer()
                .hover(|s| s.bg(t.hover))
                .child(badge(t, &item.date.year.to_string(), BadgeKind::Accent))
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .flex_col()
                        .gap(px(3.0))
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.tx)
                                .truncate()
                                .child(SharedString::from(item.title.clone())),
                        )
                        .when(!item.excerpt.is_empty(), |d| {
                            d.child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(t.tx3)
                                    .truncate()
                                    .child(SharedString::from(item.excerpt.clone())),
                            )
                        }),
                )
                .child(icon("chevron-right", 13.0, t.tx3))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        open_note_by_path(this, &path);
                        cx.notify();
                    }),
                ),
        );
    }
    card = card.child(list);
    card
}

fn render_tags_card(
    t: &ActiveTheme,
    tags: &[(String, usize)],
    cx: &mut Context<RustdianApp>,
) -> Div {
    let mut card = card_shell(t, "tag", crate::t!("stats-tags-title"), None);
    if tags.is_empty() {
        return card.child(empty_state(
            t,
            "hash",
            &crate::t!("stats-tags-empty-title"),
            &crate::t!("stats-tags-empty-desc"),
        ));
    }
    let mut wrap = div().flex().flex_wrap().gap(px(8.0)).p(px(16.0));
    for (tag, count) in tags {
        let tag_click = tag.clone();
        let label = format!("#{tag} ({count})");
        wrap = wrap.child(action_chip(
            t,
            Some("hash"),
            &label,
            cx.listener(move |this, _, _, cx| {
                open_tag_search(this, &tag_click, cx);
            }),
        ));
    }
    card = card.child(wrap);
    card
}

fn render_note_rank_card(
    t: &ActiveTheme,
    icon_name: &str,
    title: String,
    rows: &[NoteStatRow],
    show_date: bool,
    id_prefix: &'static str,
    cx: &mut Context<RustdianApp>,
) -> Div {
    let mut card = card_shell(t, icon_name, title, None);
    if rows.is_empty() {
        return card.child(empty_state(
            t,
            "file-text",
            &crate::t!("stats-list-empty"),
            "",
        ));
    }
    let mut list = div().flex().flex_col();
    for (idx, row) in rows.iter().enumerate() {
        let path = row.path.clone();
        let row_bg = if idx % 2 == 1 {
            t.table_zebra_bg()
        } else {
            gpui::transparent_black().into()
        };
        let meta = if show_date {
            format_modified_day(row.modified_ms)
        } else {
            crate::t!("stats-words-badge", count = format_number(row.words))
        };
        list = list.child(
            div()
                .id((id_prefix, idx))
                .flex()
                .items_center()
                .gap(px(10.0))
                .px(px(14.0))
                .py(px(9.0))
                .bg(row_bg)
                .when(idx > 0, |d| d.border_t_1().border_color(t.border_subtle))
                .cursor_pointer()
                .hover(|s| s.bg(t.hover))
                .child(
                    div()
                        .w(px(18.0))
                        .flex_none()
                        .text_size(px(11.0))
                        .text_color(t.tx3)
                        .child(SharedString::from((idx + 1).to_string())),
                )
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.tx)
                                .truncate()
                                .child(SharedString::from(row.title.clone())),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(t.tx3)
                                .truncate()
                                .child(SharedString::from(row.path.clone())),
                        ),
                )
                .child(badge(t, &meta, BadgeKind::Neutral))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        open_note_by_path(this, &path);
                        cx.notify();
                    }),
                ),
        );
    }
    card = card.child(list);
    card
}

fn render_health_tab(
    t: &ActiveTheme,
    s: &VaultStatsSnapshot,
    cx: &mut Context<RustdianApp>,
) -> Div {
    let summary = div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .p(px(14.0))
        .rounded(px(RADIUS_L))
        .border_1()
        .border_color(t.border_subtle)
        .bg(t.elevated)
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.0))
                .child(badge(
                    t,
                    &crate::t!("stats-health-broken-count", count = s.broken_links.len()),
                    if s.broken_links.is_empty() {
                        BadgeKind::Ok
                    } else {
                        BadgeKind::Danger
                    },
                ))
                .child(badge(
                    t,
                    &crate::t!("stats-health-orphan-count", count = s.orphan_notes.len()),
                    if s.orphan_notes.is_empty() {
                        BadgeKind::Ok
                    } else {
                        BadgeKind::Warn
                    },
                ))
                .child(badge(
                    t,
                    &crate::t!("stats-health-empty-count", count = s.empty_notes.len()),
                    if s.empty_notes.is_empty() {
                        BadgeKind::Ok
                    } else {
                        BadgeKind::Warn
                    },
                ))
                .child(badge(
                    t,
                    &crate::t!("stats-health-untagged-count", count = s.untagged_count),
                    BadgeKind::Neutral,
                )),
        )
        .child(button_sized(
            t,
            &crate::t!("stats-action-clean-orphans"),
            ButtonKind::Secondary,
            ButtonSize::Small,
            Some("photo"),
            cx.listener(|this, _, _, cx| {
                this.dispatch_ext(ExtCommand::Attach(attach_ui::Command::CleanOrphans), cx);
            }),
        ));

    div()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .w_full()
        .child(summary)
        .child(render_broken_links_card(t, &s.broken_links, cx))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(14.0))
                .w_full()
                .child(
                    div()
                        .flex_1()
                        .min_w(px(320.0))
                        .child(render_health_notes_card(
                            t,
                            "link",
                            crate::t!("stats-orphan-title"),
                            s.orphan_notes.len(),
                            &s.orphan_notes,
                            &crate::t!("stats-orphan-empty"),
                            "stats-orphan",
                            cx,
                        )),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(320.0))
                        .child(render_health_notes_card(
                            t,
                            "file-plus",
                            crate::t!("stats-empty-title"),
                            s.empty_notes.len(),
                            &s.empty_notes,
                            &crate::t!("stats-empty-empty"),
                            "stats-empty",
                            cx,
                        )),
                ),
        )
        .child(render_health_notes_card(
            t,
            "tag",
            crate::t!("stats-untagged-title"),
            s.untagged_count,
            &s.untagged_notes,
            &crate::t!("stats-untagged-empty"),
            "stats-untagged",
            cx,
        ))
}

fn render_broken_links_card(
    t: &ActiveTheme,
    broken: &[BrokenLink],
    cx: &mut Context<RustdianApp>,
) -> Div {
    let mut card = card_shell(
        t,
        "alert-triangle",
        crate::t!("stats-broken-title"),
        (!broken.is_empty()).then(|| {
            badge(
                t,
                &crate::t!("stats-count-items", count = broken.len()),
                BadgeKind::Danger,
            )
            .into_any_element()
        }),
    );
    if broken.is_empty() {
        return card.child(empty_state(
            t,
            "check",
            &crate::t!("stats-broken-empty-title"),
            &crate::t!("stats-broken-empty-desc"),
        ));
    }
    let mut list = div().flex().flex_col();
    for (idx, item) in broken.iter().enumerate() {
        let src_path = item.source_path.clone();
        let target_create = item.target.clone();
        let row_bg = if idx % 2 == 1 {
            t.table_zebra_bg()
        } else {
            gpui::transparent_black().into()
        };
        list = list.child(
            div()
                .id(("stats-broken-row", idx))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .px(px(14.0))
                .py(px(9.0))
                .bg(row_bg)
                .when(idx > 0, |d| d.border_t_1().border_color(t.border_subtle))
                .hover(|s| s.bg(t.hover))
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .gap(px(8.0))
                        .cursor_pointer()
                        .child(icon("file-text", 13.0, t.tx3))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.tx)
                                .truncate()
                                .child(SharedString::from(item.source_title.clone())),
                        )
                        .child(div().text_size(px(12.0)).text_color(t.tx3).child("→"))
                        .child(badge(t, &item.target, BadgeKind::Danger))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                open_note_by_path(this, &src_path);
                                cx.notify();
                            }),
                        ),
                )
                .child(action_chip(
                    t,
                    Some("file-plus"),
                    &crate::t!("stats-action-create-note"),
                    cx.listener(move |this, _, _, cx| {
                        create_missing_note(this, &target_create, cx);
                    }),
                )),
        );
    }
    card = card.child(list);
    card
}

#[allow(clippy::too_many_arguments)]
fn render_health_notes_card(
    t: &ActiveTheme,
    icon_name: &str,
    title: String,
    total_count: usize,
    rows: &[NoteStatRow],
    empty_label: &str,
    id_prefix: &'static str,
    cx: &mut Context<RustdianApp>,
) -> Div {
    let mut card = card_shell(
        t,
        icon_name,
        title,
        Some(
            badge(
                t,
                &crate::t!("stats-count-items", count = total_count),
                if total_count == 0 {
                    BadgeKind::Ok
                } else {
                    BadgeKind::Neutral
                },
            )
            .into_any_element(),
        ),
    );
    if rows.is_empty() {
        return card.child(empty_state(t, "check", empty_label, ""));
    }
    let mut list = div().flex().flex_col();
    for (idx, row) in rows.iter().enumerate() {
        let path = row.path.clone();
        let row_bg = if idx % 2 == 1 {
            t.table_zebra_bg()
        } else {
            gpui::transparent_black().into()
        };
        list = list.child(
            div()
                .id((id_prefix, idx))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .px(px(14.0))
                .py(px(8.5))
                .bg(row_bg)
                .when(idx > 0, |d| d.border_t_1().border_color(t.border_subtle))
                .cursor_pointer()
                .hover(|s| s.bg(t.hover))
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.tx)
                                .truncate()
                                .child(SharedString::from(row.title.clone())),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(t.tx3)
                                .truncate()
                                .child(SharedString::from(row.path.clone())),
                        ),
                )
                .child(icon("chevron-right", 13.0, t.tx3))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        open_note_by_path(this, &path);
                        cx.notify();
                    }),
                ),
        );
    }
    if total_count > rows.len() {
        list = list.child(
            div()
                .px(px(14.0))
                .py(px(8.0))
                .border_t_1()
                .border_color(t.border_subtle)
                .text_size(px(11.5))
                .text_color(t.tx3)
                .child(SharedString::from(crate::t!(
                    "stats-truncated-hint",
                    shown = rows.len(),
                    total = total_count
                ))),
        );
    }
    card = card.child(list);
    card
}

#[cfg(test)]
mod tests {
    use super::format_number;

    #[test]
    fn format_number_groups_thousands() {
        assert_eq!(format_number(0), "0");
        assert_eq!(format_number(999), "999");
        assert_eq!(format_number(1000), "1,000");
        assert_eq!(format_number(1_234_567), "1,234,567");
    }
}
