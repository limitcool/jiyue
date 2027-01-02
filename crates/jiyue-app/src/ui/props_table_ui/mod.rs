//! Lightweight cross-note YAML frontmatter properties table view.
//!
//! Pure indexing, filtering, formatting, and sorting live in [`pure`].

pub mod pure;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{
    AnyElement, Context, Div, ElementId, Entity, FontWeight, IntoElement, MouseButton,
    SharedString, Subscription, div, prelude::*, px,
};

use crate::theme::{ActiveTheme, HEADER_HEIGHT, RADIUS_L, RADIUS_S};
use crate::ui::icons::icon;
use crate::ui::widgets::controls::{
    BadgeKind, ButtonKind, ButtonSize, badge, button_sized, callout_banner, choice_chip,
    empty_state, search_bar, toggle,
};
use crate::ui::widgets::line_input::{LineInput, LineInputEvent};
use crate::{RustdianApp, ViewportMode};

const TITLE_COL_W: f32 = 260.0;
const FOLDER_COL_W: f32 = 150.0;
const WORDS_COL_W: f32 = 88.0;
const MODIFIED_COL_W: f32 = 142.0;
const PROP_COL_W: f32 = 148.0;
const ROW_PAD_X: f32 = 12.0;

#[derive(Clone)]
struct CachedIndex {
    root: PathBuf,
    revision: u64,
    index: Rc<pure::PropsTableIndex>,
}

/// Commands handled by [`run`].
#[derive(Clone, Debug)]
pub enum Command {
    Open,
    Refresh,
}

/// Module state stored in `ExtState::props_table`.
#[derive(Default)]
pub struct State {
    pub query: pure::PropsTableQuery,
    pub visible_columns: Vec<String>,
    pub columns_initialized: bool,
    pub search_input: Option<Entity<LineInput>>,
    pub _search_sub: Option<Subscription>,
    cached_index: RefCell<Option<CachedIndex>>,
}

/// Drops the cached table index so the next open or render rebuilds it from the vault.
pub fn invalidate(app: &mut RustdianApp) {
    *app.ext.props_table.cached_index.borrow_mut() = None;
}

/// Dispatches a [`Command`] for the properties table view.
pub fn run(app: &mut RustdianApp, cmd: Command, cx: &mut Context<RustdianApp>) {
    ensure_search_input(app, cx);
    let t = app.theme;
    if let Some(inp) = &app.ext.props_table.search_input {
        let placeholder = crate::t!("props-table-search-placeholder");
        inp.update(cx, |i, cx| {
            i.set_theme(t, cx);
            i.set_placeholder(placeholder, cx);
        });
    }

    match cmd {
        Command::Open => {
            app.viewport_mode = ViewportMode::PropsTable;
            let root_changed = app
                .ext
                .props_table
                .cached_index
                .borrow()
                .as_ref()
                .is_some_and(|c| c.root != app.vault.root_dir);
            if root_changed {
                app.ext.props_table.columns_initialized = false;
                app.ext.props_table.visible_columns.clear();
                clear_filters(app, cx);
            }
            let index = get_or_build_index(app);
            if !app.ext.props_table.columns_initialized {
                app.ext.props_table.visible_columns = pure::default_visible_columns(&index);
                app.ext.props_table.columns_initialized = true;
            }
            if let Some(inp) = &app.ext.props_table.search_input {
                let current_text = app.ext.props_table.query.text.clone();
                inp.update(cx, |i, cx| {
                    if i.text() != current_text {
                        i.set_text(&current_text, cx);
                    }
                });
            }
        }
        Command::Refresh => {
            let root_changed = app
                .ext
                .props_table
                .cached_index
                .borrow()
                .as_ref()
                .is_some_and(|c| c.root != app.vault.root_dir);
            if root_changed {
                app.ext.props_table.columns_initialized = false;
                app.ext.props_table.visible_columns.clear();
                clear_filters(app, cx);
            }
            invalidate(app);
            let index = get_or_build_index(app);
            if !app.ext.props_table.columns_initialized {
                app.ext.props_table.visible_columns = pure::default_visible_columns(&index);
                app.ext.props_table.columns_initialized = true;
            }
        }
    }
    cx.notify();
}

fn ensure_search_input(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    if app.ext.props_table.search_input.is_some() {
        return;
    }
    let t = app.theme;
    let input = cx.new(|cx| {
        let mut inp = LineInput::new(cx, crate::t!("props-table-search-placeholder"));
        inp.set_theme(t, cx);
        inp.set_borderless(true, cx);
        inp
    });
    let sub = cx.subscribe(
        &input,
        |this: &mut RustdianApp, _, ev: &LineInputEvent, cx| match ev {
            LineInputEvent::Changed(text) | LineInputEvent::Submit(text) => {
                this.ext.props_table.query.text = text.clone();
                cx.notify();
            }
            LineInputEvent::Cancel => {
                this.ext.props_table.query.text.clear();
                if let Some(inp) = &this.ext.props_table.search_input {
                    inp.update(cx, |i, cx| i.set_text("", cx));
                }
                cx.notify();
            }
        },
    );
    app.ext.props_table._search_sub = Some(sub);
    app.ext.props_table.search_input = Some(input);
}

fn get_or_build_index(app: &RustdianApp) -> Rc<pure::PropsTableIndex> {
    let root = &app.vault.root_dir;
    let revision = app.vault.revision;
    {
        let cache = app.ext.props_table.cached_index.borrow();
        if let Some(entry) = cache.as_ref()
            && entry.root == *root
            && entry.revision == revision
        {
            return Rc::clone(&entry.index);
        }
    }
    let index = Rc::new(pure::build_index(&app.vault));
    *app.ext.props_table.cached_index.borrow_mut() = Some(CachedIndex {
        root: root.clone(),
        revision,
        index: Rc::clone(&index),
    });
    index
}

fn resolved_visible_columns(state: &State, index: &pure::PropsTableIndex) -> Vec<String> {
    if !state.columns_initialized {
        return pure::default_visible_columns(index);
    }
    state
        .visible_columns
        .iter()
        .filter(|k| index.property_columns.iter().any(|(ck, _)| ck == *k))
        .cloned()
        .collect()
}

fn toggle_visible_column(app: &mut RustdianApp, key: &str, index: &pure::PropsTableIndex) {
    let state = &mut app.ext.props_table;
    if !state.columns_initialized {
        state.visible_columns = pure::default_visible_columns(index);
        state.columns_initialized = true;
    }
    if let Some(pos) = state.visible_columns.iter().position(|k| k == key) {
        state.visible_columns.remove(pos);
    } else {
        state.visible_columns.push(key.to_string());
    }
}

fn clear_filters(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let state = &mut app.ext.props_table;
    state.query.text.clear();
    state.query.folder = None;
    state.query.tag = None;
    state.query.property_filter_key = None;
    state.query.property_filter_value.clear();
    state.query.only_with_props = false;
    if let Some(inp) = &state.search_input {
        inp.update(cx, |i, cx| i.set_text("", cx));
    }
}

/// Renders the full properties table viewport.
pub fn render_view(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> impl IntoElement + use<> {
    let t = app.theme;
    let m = app.ui_style.metrics();
    let index = get_or_build_index(app);
    let state = &app.ext.props_table;
    let query = &state.query;
    let visible_cols = resolved_visible_columns(state, &index);
    let matched = pure::query_rows(&index, query);
    let total_matched = matched.len();
    let shown_rows = &matched[..total_matched.min(pure::MAX_RENDER_ROWS)];
    let active_filters = pure::active_filter_count(query);

    let top_bar = render_top_bar(&t, state, total_matched, active_filters, cx);
    let filter_strip = render_filter_strip(&t, &index, query, &visible_cols, cx);
    let table_area = render_table(&t, query, &visible_cols, shown_rows, total_matched, cx);

    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .overflow_hidden()
        .bg(t.surface)
        .font_family(crate::ui::fonts::ui_name())
        .when(m.floating_sheet, |d| {
            d.mx(px(6.0))
                .mb(px(4.0))
                .rounded(px(RADIUS_L))
                .border_1()
                .border_color(t.border_subtle)
                .shadow(t.shadow_card())
        })
        .child(top_bar)
        .child(filter_strip)
        .child(table_area)
}

fn render_top_bar(
    t: &ActiveTheme,
    state: &State,
    total_matched: usize,
    active_filters: usize,
    cx: &mut Context<RustdianApp>,
) -> Div {
    let has_search_text = !state.query.text.trim().is_empty();
    let clear_search = has_search_text.then(|| {
        div()
            .id("props-table-search-clear")
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(18.0))
            .rounded(px(RADIUS_S))
            .cursor_pointer()
            .hover(|s| s.bg(t.hover))
            .child(icon("x", 12.0, t.tx3))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.ext.props_table.query.text.clear();
                    if let Some(inp) = &this.ext.props_table.search_input {
                        inp.update(cx, |i, cx| i.set_text("", cx));
                    }
                    cx.notify();
                }),
            )
            .into_any_element()
    });

    let search_el: AnyElement = if let Some(inp) = &state.search_input {
        inp.clone().into_any_element()
    } else {
        div()
            .flex()
            .items_center()
            .h_full()
            .text_size(px(12.5))
            .text_color(t.tx3)
            .child(SharedString::from(crate::t!(
                "props-table-search-placeholder"
            )))
            .into_any_element()
    };

    let only_with_props = state.query.only_with_props;
    let only_props_ctrl = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.0))
        .child(
            div()
                .text_size(px(12.0))
                .text_color(t.tx2)
                .whitespace_nowrap()
                .child(SharedString::from(crate::t!("props-table-only-with-props"))),
        )
        .child(toggle(
            t,
            only_with_props,
            cx.listener(|this, _, _, cx| {
                this.ext.props_table.query.only_with_props =
                    !this.ext.props_table.query.only_with_props;
                cx.notify();
            }),
        ));

    let count_label = crate::t!("props-table-count", count = total_matched);

    let mut right = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.0))
        .child(only_props_ctrl);

    if active_filters > 0 {
        right = right.child(button_sized(
            t,
            &crate::t!("props-table-clear-filters"),
            ButtonKind::Ghost,
            ButtonSize::Small,
            Some("x"),
            cx.listener(|this, _, _, cx| {
                clear_filters(this, cx);
                cx.notify();
            }),
        ));
    }

    right = right
        .child(button_sized(
            t,
            &crate::t!("props-table-refresh"),
            ButtonKind::Secondary,
            ButtonSize::Small,
            Some("refresh"),
            cx.listener(|this, _, _, cx| {
                run(this, Command::Refresh, cx);
            }),
        ))
        .child(button_sized(
            t,
            &crate::t!("props-table-back-to-editor"),
            ButtonKind::Primary,
            ButtonSize::Small,
            Some("chevron-left"),
            cx.listener(|this, _, _, cx| {
                this.viewport_mode = ViewportMode::Editor;
                cx.notify();
            }),
        ));

    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(10.0))
        .min_h(px(HEADER_HEIGHT + 12.0))
        .px(px(14.0))
        .py(px(8.0))
        .bg(t.panel)
        .border_b_1()
        .border_color(t.border_subtle)
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(7.0))
                .child(icon("table", 16.0, t.ac))
                .child(
                    div()
                        .text_size(px(14.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.tx)
                        .whitespace_nowrap()
                        .child(SharedString::from(crate::t!("props-table-title"))),
                )
                .child(badge(
                    t,
                    &count_label,
                    if total_matched == 0 {
                        BadgeKind::Neutral
                    } else {
                        BadgeKind::Accent
                    },
                )),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(160.0))
                .max_w(px(360.0))
                .child(search_bar(
                    t,
                    search_el,
                    30.0,
                    has_search_text,
                    clear_search,
                )),
        )
        .child(div().flex_1())
        .child(right)
}

fn render_filter_strip(
    t: &ActiveTheme,
    index: &Rc<pure::PropsTableIndex>,
    query: &pure::PropsTableQuery,
    visible_cols: &[String],
    cx: &mut Context<RustdianApp>,
) -> Div {
    let mut strip = div()
        .flex()
        .flex_col()
        .flex_none()
        .gap(px(6.0))
        .px(px(14.0))
        .py(px(8.0))
        .bg(ActiveTheme::with_alpha(t.panel, 0.55))
        .border_b_1()
        .border_color(t.border_subtle);

    if index.folders.is_empty() && index.tags.is_empty() && index.property_columns.is_empty() {
        return strip.py(px(0.0)).border_b_0();
    }

    let all_label = crate::t!("props-table-filter-all");

    if !index.folders.is_empty() {
        let mut row = chip_row_shell(t, "folder", &crate::t!("props-table-filter-folder"));
        row = row.child(choice_chip(
            t,
            &all_label,
            query.folder.is_none(),
            cx.listener(|this, _, _, cx| {
                this.ext.props_table.query.folder = None;
                cx.notify();
            }),
        ));
        for folder in index.folders.iter().take(pure::MAX_FOLDER_CHIPS) {
            let selected = query.folder.as_deref() == Some(folder.as_str());
            let f_val = folder.clone();
            row = row.child(choice_chip(
                t,
                folder,
                selected,
                cx.listener(move |this, _, _, cx| {
                    if this.ext.props_table.query.folder.as_deref() == Some(f_val.as_str()) {
                        this.ext.props_table.query.folder = None;
                    } else {
                        this.ext.props_table.query.folder = Some(f_val.clone());
                    }
                    cx.notify();
                }),
            ));
        }
        let overflow = index.folders.len().saturating_sub(pure::MAX_FOLDER_CHIPS);
        if overflow > 0 {
            row = row.child(badge(
                t,
                &crate::t!("props-table-more-count", count = overflow),
                BadgeKind::Neutral,
            ));
        }
        strip = strip.child(row);
    }

    if !index.tags.is_empty() {
        let mut row = chip_row_shell(t, "tag", &crate::t!("props-table-filter-tag"));
        row = row.child(choice_chip(
            t,
            &all_label,
            query.tag.is_none(),
            cx.listener(|this, _, _, cx| {
                this.ext.props_table.query.tag = None;
                cx.notify();
            }),
        ));
        for tag in index.tags.iter().take(pure::MAX_TAG_CHIPS) {
            let selected = query.tag.as_deref() == Some(tag.as_str());
            let t_val = tag.clone();
            row = row.child(choice_chip(
                t,
                tag,
                selected,
                cx.listener(move |this, _, _, cx| {
                    if this.ext.props_table.query.tag.as_deref() == Some(t_val.as_str()) {
                        this.ext.props_table.query.tag = None;
                    } else {
                        this.ext.props_table.query.tag = Some(t_val.clone());
                    }
                    cx.notify();
                }),
            ));
        }
        let overflow = index.tags.len().saturating_sub(pure::MAX_TAG_CHIPS);
        if overflow > 0 {
            row = row.child(badge(
                t,
                &crate::t!("props-table-more-count", count = overflow),
                BadgeKind::Neutral,
            ));
        }
        strip = strip.child(row);
    }

    if !index.property_columns.is_empty() {
        let mut row = chip_row_shell(t, "sliders", &crate::t!("props-table-filter-columns"));
        for (key, _) in index.property_columns.iter().take(pure::MAX_PROP_CHIPS) {
            let selected = visible_cols.iter().any(|c| c == key);
            let k_val = key.clone();
            let idx_ref = Rc::clone(index);
            row = row.child(choice_chip(
                t,
                key,
                selected,
                cx.listener(move |this, _, _, cx| {
                    toggle_visible_column(this, &k_val, &idx_ref);
                    cx.notify();
                }),
            ));
        }
        let overflow = index
            .property_columns
            .len()
            .saturating_sub(pure::MAX_PROP_CHIPS);
        if overflow > 0 {
            row = row.child(badge(
                t,
                &crate::t!("props-table-more-count", count = overflow),
                BadgeKind::Neutral,
            ));
        }
        strip = strip.child(row);
    }

    strip
}

fn chip_row_shell(t: &ActiveTheme, icon_name: &'static str, label: &str) -> Div {
    div().flex().flex_wrap().items_center().gap(px(6.0)).child(
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(5.0))
            .w(px(68.0))
            .text_size(px(11.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(t.tx3)
            .child(icon(icon_name, 12.5, t.tx3))
            .child(SharedString::from(label.to_string())),
    )
}

fn render_table(
    t: &ActiveTheme,
    query: &pure::PropsTableQuery,
    visible_cols: &[String],
    rows: &[&pure::PropNoteRow],
    total_matched: usize,
    cx: &mut Context<RustdianApp>,
) -> AnyElement {
    if rows.is_empty() {
        return div()
            .flex_1()
            .flex()
            .items_center()
            .justify_center()
            .child(empty_state(
                t,
                "file-text",
                &crate::t!("props-table-empty-title"),
                &crate::t!("props-table-empty-desc"),
            ))
            .into_any_element();
    }

    let min_table_w = TITLE_COL_W
        + FOLDER_COL_W
        + WORDS_COL_W
        + MODIFIED_COL_W
        + (visible_cols.len() as f32 * PROP_COL_W)
        + (ROW_PAD_X * 2.0);

    let header = render_table_header(t, query, visible_cols, cx);
    let root_folder_label = crate::t!("props-table-root-folder");

    let mut body = div().flex().flex_col().w_full();
    for (i, row) in rows.iter().enumerate() {
        let note_index = row.note_index;
        let is_zebra = i % 2 == 1;
        let row_bg = if is_zebra {
            t.table_zebra_bg()
        } else {
            gpui::transparent_black().into()
        };
        let hover_bg = t.hover;
        let folder_text = if row.folder.is_empty() {
            root_folder_label.as_str()
        } else {
            row.folder.as_str()
        };
        let modified_text = pure::format_modified_ms(row.modified_ms);

        let mut el = div()
            .id(ElementId::NamedInteger(
                SharedString::from("props-table-row"),
                i as u64,
            ))
            .flex()
            .items_center()
            .w_full()
            .h(px(34.0))
            .px(px(ROW_PAD_X))
            .bg(row_bg)
            .border_b_1()
            .border_color(t.border_subtle)
            .cursor_pointer()
            .hover(move |s| s.bg(hover_bg))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    this.open_note_by_index(note_index);
                    this.viewport_mode = ViewportMode::Editor;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(6.0))
                    .w(px(TITLE_COL_W))
                    .pr(px(10.0))
                    .overflow_hidden()
                    .child(icon("file-text", 13.5, t.tx3))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.tx)
                            .child(SharedString::from(row.title.clone())),
                    ),
            )
            .child(table_text_cell(
                FOLDER_COL_W,
                folder_text,
                if row.folder.is_empty() { t.tx3 } else { t.tx2 },
                false,
            ))
            .child(table_text_cell(
                WORDS_COL_W,
                &row.words.to_string(),
                t.tx2,
                true,
            ))
            .child(table_text_cell(
                MODIFIED_COL_W,
                &modified_text,
                t.tx3,
                false,
            ));

        for key in visible_cols {
            let val = row.prop_display(key);
            el = el.child(table_text_cell(
                PROP_COL_W,
                val,
                if val.is_empty() { t.fg_disabled } else { t.tx2 },
                false,
            ));
        }

        body = body.child(el.child(div().flex_1()));
    }

    let mut wrapper = div().flex().flex_col().flex_1().min_h_0().min_w_0().child(
        div()
            .id("props-table-x-scroll")
            .flex_1()
            .min_h_0()
            .min_w_0()
            .overflow_x_scroll()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .h_full()
                    .w_full()
                    .min_w(px(min_table_w))
                    .child(header)
                    .child(
                        div()
                            .id("props-table-y-scroll")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .child(body),
                    ),
            ),
    );

    if total_matched > pure::MAX_RENDER_ROWS {
        let msg = crate::t!(
            "props-table-truncated",
            shown = pure::MAX_RENDER_ROWS,
            total = total_matched
        );
        wrapper = wrapper.child(
            div()
                .flex_none()
                .px(px(12.0))
                .py(px(8.0))
                .border_t_1()
                .border_color(t.border_subtle)
                .bg(t.panel)
                .child(callout_banner(t, "info-circle", &msg, BadgeKind::Neutral)),
        );
    }

    wrapper.into_any_element()
}

fn render_table_header(
    t: &ActiveTheme,
    query: &pure::PropsTableQuery,
    visible_cols: &[String],
    cx: &mut Context<RustdianApp>,
) -> Div {
    let mut header = div()
        .flex()
        .flex_none()
        .items_center()
        .w_full()
        .h(px(34.0))
        .px(px(ROW_PAD_X))
        .bg(t.table_header_bg())
        .border_b_1()
        .border_color(t.border_default);

    header = header
        .child(header_cell(
            t,
            "props-hdr-title",
            TITLE_COL_W,
            &crate::t!("props-table-col-title"),
            pure::SortColumn::Title,
            query,
            false,
            cx,
        ))
        .child(header_cell(
            t,
            "props-hdr-folder",
            FOLDER_COL_W,
            &crate::t!("props-table-col-folder"),
            pure::SortColumn::Folder,
            query,
            false,
            cx,
        ))
        .child(header_cell(
            t,
            "props-hdr-words",
            WORDS_COL_W,
            &crate::t!("props-table-col-words"),
            pure::SortColumn::Words,
            query,
            true,
            cx,
        ))
        .child(header_cell(
            t,
            "props-hdr-modified",
            MODIFIED_COL_W,
            &crate::t!("props-table-col-modified"),
            pure::SortColumn::Modified,
            query,
            false,
            cx,
        ));

    for (idx, key) in visible_cols.iter().enumerate() {
        let id = ElementId::NamedInteger(SharedString::from("props-hdr-col"), idx as u64);
        header = header.child(header_cell_id(
            t,
            id,
            PROP_COL_W,
            key,
            pure::SortColumn::Property(key.clone()),
            query,
            false,
            cx,
        ));
    }

    header.child(div().flex_1())
}

#[allow(clippy::too_many_arguments)]
fn header_cell(
    t: &ActiveTheme,
    id: &'static str,
    width: f32,
    label: &str,
    col: pure::SortColumn,
    query: &pure::PropsTableQuery,
    align_right: bool,
    cx: &mut Context<RustdianApp>,
) -> impl IntoElement + use<> {
    header_cell_id(
        t,
        ElementId::Name(SharedString::from(id)),
        width,
        label,
        col,
        query,
        align_right,
        cx,
    )
}

#[allow(clippy::too_many_arguments)]
fn header_cell_id(
    t: &ActiveTheme,
    id: ElementId,
    width: f32,
    label: &str,
    col: pure::SortColumn,
    query: &pure::PropsTableQuery,
    align_right: bool,
    cx: &mut Context<RustdianApp>,
) -> impl IntoElement + use<> {
    let active = query.sort_by == col;
    let arrow_icon = if active {
        if query.sort_asc {
            "arrow-up"
        } else {
            "arrow-down"
        }
    } else {
        "arrows-sort"
    };
    let arrow_color = if active {
        t.ac
    } else {
        ActiveTheme::with_alpha(t.tx3, 0.45)
    };
    let fg = if active { t.ac } else { t.tx2 };
    let hover_bg = t.hover;

    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .when(align_right, |d| d.justify_end())
        .gap(px(4.0))
        .w(px(width))
        .h_full()
        .pr(px(10.0))
        .pl(px(4.0))
        .rounded(px(RADIUS_S))
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| {
                pure::toggle_sort(&mut this.ext.props_table.query, col.clone());
                cx.notify();
            }),
        )
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_size(px(11.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(fg)
                .child(SharedString::from(label.to_string())),
        )
        .child(icon(
            arrow_icon,
            if active { 12.0 } else { 11.5 },
            arrow_color,
        ))
}

fn table_text_cell(width: f32, text: &str, color: gpui::Rgba, align_right: bool) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .when(align_right, |d| d.justify_end())
        .w(px(width))
        .pr(px(10.0))
        .pl(px(4.0))
        .overflow_hidden()
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_size(px(12.0))
                .text_color(color)
                .child(SharedString::from(text.to_string())),
        )
}
