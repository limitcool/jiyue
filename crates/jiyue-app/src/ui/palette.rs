//! Command palette and quick switcher (Ctrl+K: notes first, Ctrl+P: commands first).
//! Layout follows the original palette mock-up.

use crate::ui::{ext, folder_key, keymap};
use gpui::{
    AnyElement, Context, ElementId, Entity, FontWeight, IntoElement, KeyDownEvent, MouseButton,
    ScrollHandle, SharedString, Subscription, div, prelude::*, px,
};

use crate::theme::{ActiveTheme, RADIUS_S, RADIUS_XL, ThemeKind};
use crate::ui::icons::icon;
use crate::ui::widgets::{LineInput, LineInputEvent};
use crate::{AppCommand, RustdianApp};

/// Notes shown under 最近笔记 when the query is empty.
const RECENT_LIMIT: usize = 3;
/// Upper bound on note matches for a typed query (keeps rendering cheap in big vaults).
const SEARCH_LIMIT: usize = 50;
const LIST_MAX_HEIGHT: f32 = 440.0;
// i18n-allow-cjk: section identity, replaced by `section_heading` before it reaches the UI.
const RECENT_LABEL: &str = "最近笔记";
// i18n-allow-cjk: see above.
const COMMAND_LABEL: &str = "命令";

/// The localized heading for a section. `build_sections` keys sections by the constants above, and
/// the rows themselves are untouched, so the palette's ordering logic keeps working.
fn section_heading(label: &'static str) -> String {
    match label {
        RECENT_LABEL => crate::t!("palette-section-recent"),
        COMMAND_LABEL => crate::t!("palette-section-commands"),
        other => other.to_string(),
    }
}
/// Command rows for an empty query in quick-switch mode (Ctrl+K), in display order.
///
/// Rows are identified by `AppCommand` rather than by label: the label doubles as the pinyin
/// search key and stays Chinese in both locales.
const EMPTY_SWITCH_COMMANDS: [AppCommand; 4] = [
    AppCommand::NewNote,
    AppCommand::CycleTheme,
    AppCommand::OpenGraph,
    AppCommand::SplitRight,
];
/// Command rows for an empty query in command mode (Ctrl+P), in display order.
const EMPTY_COMMAND_MODE_COMMANDS: [AppCommand; 8] = [
    AppCommand::NewNote,
    AppCommand::OpenToday,
    AppCommand::OpenGraph,
    AppCommand::SplitRight,
    AppCommand::CycleTheme,
    AppCommand::OpenSettings,
    AppCommand::ToggleSidebar,
    AppCommand::SaveNote,
];
/// Placeholder of the query field.
fn placeholder() -> String {
    crate::t!("palette-placeholder")
}

/// One selectable row: an index into `vault.notes` or into `commands()`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    Note(usize),
    Command(usize),
}

/// Non-empty sections in visual order, each with its heading.
pub type Sections = Vec<(&'static str, Vec<Entry>)>;

/// A row of the 命令 section.
#[derive(Clone)]
pub struct PaletteCommand {
    pub label: &'static str,
    pub icon: &'static str,
    /// Shortcut text shown as a chip, read from the registry (`ui/keymap.rs`); empty when unbound.
    pub shortcut: String,
    pub danger: bool,
    pub command: AppCommand,
}

/// Palette state. The selection is an index into the flattened rows (both sections).
#[derive(Default)]
pub struct PaletteState {
    pub selected: usize,
    /// Scroll handle of the result list; used to keep the selected row visible.
    pub scroll: ScrollHandle,
    /// Set once the palette has been seen open; the query and selection reset on each open.
    pub was_open: bool,
    /// The query field (IME-capable). `RustdianApp::palette_query` mirrors its text.
    pub input: Option<Entity<LineInput>>,
    /// Subscriptions of `input`, kept alive here.
    pub subs: Vec<Subscription>,
}

/// The command list in display order.
pub fn commands() -> Vec<PaletteCommand> {
    let mut list = vec![
        cmd(
            "新建笔记", // i18n-allow-cjk: pinyin/search key; shown via `display_label`
            "square-rounded-plus",
            "Ctrl N",
            AppCommand::NewNote,
        ),
        cmd("保存笔记", "check", "", AppCommand::SaveNote), // i18n-allow-cjk: pinyin/search key; shown via `display_label`
        cmd(
            "今日日记", // i18n-allow-cjk: pinyin/search key; shown via `display_label`
            "calendar-event",
            "Ctrl Shift D",
            AppCommand::OpenToday,
        ),
        cmd("上一篇日记", "chevron-left", "", AppCommand::DailyPrev), // i18n-allow-cjk: pinyin/search key; shown via `display_label`
        cmd("下一篇日记", "chevron-right", "", AppCommand::DailyNext), // i18n-allow-cjk: pinyin/search key; shown via `display_label`
        cmd("打开知识图谱", "affiliate", "Ctrl G", AppCommand::OpenGraph), // i18n-allow-cjk: pinyin/search key; shown via `display_label`
        cmd("写作统计与健康度", "clock", "", AppCommand::OpenStats), // i18n-allow-cjk: pinyin/search key; shown via `display_label`
        cmd("属性表格视图", "table", "", AppCommand::OpenPropsTable), // i18n-allow-cjk: pinyin/search key; shown via `display_label`
        cmd("网页剪藏", "globe", "", AppCommand::OpenWebClipper), // i18n-allow-cjk: pinyin/search key; shown via `display_label`
        cmd("随机漫步", "sparkles", "", AppCommand::OpenRandomNote), // i18n-allow-cjk: pinyin/search key; shown via `display_label`
        cmd(
            "切换打字机滚动", // i18n-allow-cjk: pinyin/search key; shown via `display_label`
            "arrows-sort",
            "",
            AppCommand::ToggleTypewriterMode,
        ),
        cmd(
            "向右拆分", // i18n-allow-cjk: pinyin/search key; shown via `display_label`
            "layout-columns",
            "Ctrl \\",
            AppCommand::SplitRight,
        ),
        cmd("向下拆分", "arrow-down", "", AppCommand::SplitDown), // i18n-allow-cjk: pinyin/search key; shown via `display_label`
        cmd("关闭分屏", "x", "", AppCommand::CloseSplit), // i18n-allow-cjk: pinyin/search key; shown via `display_label`
        cmd("后退", "chevron-left", "", AppCommand::NavBack), // i18n-allow-cjk: pinyin/search key; shown via `display_label`
        cmd("前进", "chevron-right", "", AppCommand::NavForward), // i18n-allow-cjk: pinyin/search key; shown via `display_label`
        cmd("切换侧栏", "folder", "Ctrl B", AppCommand::ToggleSidebar), // i18n-allow-cjk: pinyin/search key; shown via `display_label`
        cmd(
            "切换右栏", // i18n-allow-cjk: pinyin/search key; shown via `display_label`
            "layout-sidebar-right",
            "",
            AppCommand::ToggleRightPanel,
        ),
        cmd(
            "插入脚注", // i18n-allow-cjk: pinyin/search key; shown via `display_label`
            "hash",
            "",
            AppCommand::Ext(crate::ui::ext::ExtCommand::InsertFootnote),
        ),
        cmd(
            "切换当前折叠", // i18n-allow-cjk: pinyin/search key; shown via `display_label`
            "chevron-right",
            "Ctrl Shift [",
            AppCommand::Ext(crate::ui::ext::ExtCommand::ToggleFold),
        ),
        cmd(
            "全部折叠", // i18n-allow-cjk: pinyin/search key; shown via `display_label`
            "chevron-right",
            "Ctrl Alt [",
            AppCommand::Ext(crate::ui::ext::ExtCommand::FoldAll),
        ),
        cmd(
            "全部展开", // i18n-allow-cjk: pinyin/search key; shown via `display_label`
            "chevron-down",
            "Ctrl Alt ]",
            AppCommand::Ext(crate::ui::ext::ExtCommand::UnfoldAll),
        ),
        cmd("打开设置", "settings", "Ctrl ,", AppCommand::OpenSettings), // i18n-allow-cjk: pinyin/search key; shown via `display_label`
        cmd(
            "循环切换视图模式", // i18n-allow-cjk: pinyin/search key; shown via `display_label`
            "eye",
            "Ctrl M",
            AppCommand::CycleViewMode,
        ),
        cmd(
            "切换阅读/编辑模式", // i18n-allow-cjk: pinyin/search key; shown via `display_label`
            "book-2",
            "Ctrl Shift M",
            AppCommand::ToggleReadMode,
        ),
        cmd("切换禅模式", "focus-2", "Alt Z", AppCommand::ToggleZenMode), // i18n-allow-cjk: pinyin/search key; shown via `display_label`
        cmd(
            "切换界面风格", // i18n-allow-cjk: pinyin/search key; shown via `display_label`
            "layout-columns",
            "",
            AppCommand::CycleUiStyle,
        ),
        cmd(
            "打开界面风格引导…", // i18n-allow-cjk: pinyin/search key; shown via `display_label`
            "sparkles",
            "",
            AppCommand::OpenStyleOnboarding,
        ),
        cmd("切换主题", "palette", "Ctrl T", AppCommand::CycleTheme), // i18n-allow-cjk: pinyin/search key; shown via `display_label`
        cmd("放大正文字号", "text-size", "Ctrl =", AppCommand::ZoomIn), // i18n-allow-cjk: pinyin/search key; shown via `display_label`
        cmd("缩小正文字号", "text-size", "Ctrl -", AppCommand::ZoomOut), // i18n-allow-cjk: pinyin/search key; shown via `display_label`
        cmd("重置正文字号", "text-size", "Ctrl 0", AppCommand::ZoomReset), // i18n-allow-cjk: pinyin/search key; shown via `display_label`
        cmd(
            "主题：纸", // i18n-allow-cjk: pinyin/search key; shown via `display_label`
            "palette",
            "",
            AppCommand::SetTheme(ThemeKind::Paper),
        ),
        cmd(
            "主题：墨", // i18n-allow-cjk: pinyin/search key; shown via `display_label`
            "palette",
            "",
            AppCommand::SetTheme(ThemeKind::Ink),
        ),
        cmd(
            "主题：苔", // i18n-allow-cjk: pinyin/search key; shown via `display_label`
            "palette",
            "",
            AppCommand::SetTheme(ThemeKind::Moss),
        ),
        cmd(
            "主题：石墨", // i18n-allow-cjk: pinyin/search key; shown via `display_label`
            "palette",
            "",
            AppCommand::SetTheme(ThemeKind::Graphite),
        ),
        cmd(
            "主题：雾", // i18n-allow-cjk: pinyin/search key; shown via `display_label`
            "palette",
            "",
            AppCommand::SetTheme(ThemeKind::Fog),
        ),
    ];
    // Rows contributed by feature modules come after the built-in ones. `删除当前笔记` lives only
    // in the files module (confirm dialog + trash); it is the single danger row.
    list.extend(ext::palette_commands().into_iter().map(|c| PaletteCommand {
        label: c.label,
        icon: c.icon,
        shortcut: keymap::shortcut_for(&c.command),
        danger: matches!(
            c.command,
            AppCommand::Ext(crate::ui::ext::ExtCommand::Files(
                crate::ui::files_ui::Command::DeleteActive
            ))
        ),
        command: c.command,
    }));
    list
}

fn cmd(
    label: &'static str,
    icon: &'static str,
    _shortcut: &'static str,
    command: AppCommand,
) -> PaletteCommand {
    PaletteCommand {
        label,
        icon,
        shortcut: keymap::shortcut_for(&command),
        danger: false,
        command,
    }
}

/// The Fluent message that displays a built-in command's row.
///
/// `PaletteCommand::label` stays the Chinese string because it doubles as the pinyin and search
/// key (`label_matches`, and the preset row lists). Rows contributed by other modules carry ids
/// that are not in this table and keep showing their own label.
fn display_label(command: &AppCommand) -> Option<String> {
    Some(match command {
        AppCommand::NewNote => crate::t!("palette-new-note"),
        AppCommand::SaveNote => crate::t!("palette-save-note"),
        AppCommand::OpenToday => crate::t!("palette-open-today"),
        AppCommand::DailyPrev => crate::t!("palette-daily-prev"),
        AppCommand::DailyNext => crate::t!("palette-daily-next"),
        AppCommand::OpenGraph => crate::t!("palette-open-graph"),
        AppCommand::OpenStats => crate::t!("stats-title"),
        AppCommand::OpenPropsTable => crate::t!("props-table-title"),
        AppCommand::OpenWebClipper => crate::t!("clipper-title"),
        AppCommand::OpenRandomNote => crate::t!("stats-action-random"),
        AppCommand::ToggleTypewriterMode => crate::t!("typewriter-mode"),
        AppCommand::SplitRight => crate::t!("palette-split-right"),
        AppCommand::SplitDown => crate::t!("palette-split-down"),
        AppCommand::CloseSplit => crate::t!("palette-close-split"),
        AppCommand::NavBack => crate::t!("palette-nav-back"),
        AppCommand::NavForward => crate::t!("palette-nav-forward"),
        AppCommand::ToggleSidebar => crate::t!("palette-toggle-sidebar"),
        AppCommand::ToggleRightPanel => crate::t!("palette-toggle-right-panel"),
        AppCommand::OpenSettings => crate::t!("palette-open-settings"),
        AppCommand::CycleViewMode => crate::t!("palette-cycle-view-mode"),
        AppCommand::ToggleReadMode => crate::t!("palette-toggle-read-mode"),
        AppCommand::ToggleZenMode => crate::t!("palette-toggle-zen-mode"),
        AppCommand::CycleUiStyle => crate::t!("palette-cycle-ui-style"),
        AppCommand::OpenStyleOnboarding => crate::t!("palette-open-style-tour"),
        AppCommand::CycleTheme => crate::t!("palette-cycle-theme"),
        AppCommand::ZoomIn => crate::t!("palette-zoom-in"),
        AppCommand::ZoomOut => crate::t!("palette-zoom-out"),
        AppCommand::ZoomReset => crate::t!("palette-zoom-reset"),
        AppCommand::SetTheme(ThemeKind::Paper) => crate::t!("palette-theme-paper"),
        AppCommand::SetTheme(ThemeKind::Ink) => crate::t!("palette-theme-ink"),
        AppCommand::SetTheme(ThemeKind::Moss) => crate::t!("palette-theme-moss"),
        AppCommand::SetTheme(ThemeKind::Graphite) => crate::t!("palette-theme-graphite"),
        AppCommand::SetTheme(ThemeKind::Fog) => crate::t!("palette-theme-fog"),
        AppCommand::Ext(crate::ui::ext::ExtCommand::InsertFootnote) => {
            crate::t!("palette-insert-footnote")
        }
        AppCommand::Ext(crate::ui::ext::ExtCommand::ToggleFold) => crate::t!("palette-toggle-fold"),
        AppCommand::Ext(crate::ui::ext::ExtCommand::FoldAll) => crate::t!("palette-fold-all"),
        AppCommand::Ext(crate::ui::ext::ExtCommand::UnfoldAll) => crate::t!("palette-unfold-all"),
        AppCommand::Ext(crate::ui::ext::ExtCommand::Attach(c)) => match c {
            crate::ui::attach_ui::Command::PasteImage => crate::t!("attach-cmd-paste-image"),
            crate::ui::attach_ui::Command::InsertEmbed => crate::t!("attach-cmd-insert-embed"),
            crate::ui::attach_ui::Command::CopyBlockLink => crate::t!("attach-cmd-copy-block-link"),
            crate::ui::attach_ui::Command::AttachmentSettings => crate::t!("attach-cmd-settings"),
            crate::ui::attach_ui::Command::ToggleProperties => {
                crate::t!("attach-cmd-toggle-properties")
            }
            crate::ui::attach_ui::Command::CleanOrphans => crate::t!("attach-cmd-clean-orphans"),
        },
        _ => return None,
    })
}

/// Case-insensitive + pinyin/initial match. `query` must already be trimmed and lowercased.
fn label_matches(label: &str, query: &str) -> bool {
    super::pinyin_match::matches(label, query)
}

fn normalize(query: &str) -> String {
    query.trim().to_lowercase()
}

/// Note indices for 最近笔记. Empty query: open tabs first, then vault order, capped at
/// `RECENT_LIMIT`. Typed query: every note whose title matches (including pinyin/initials),
/// sorted by match score descending, capped at `SEARCH_LIMIT`.
pub fn note_rows(titles: &[&str], open_tabs: &[usize], query: &str) -> Vec<usize> {
    let query = normalize(query);
    if query.is_empty() {
        let mut out: Vec<usize> = Vec::new();
        for idx in open_tabs.iter().copied().chain(0..titles.len()) {
            if idx < titles.len() && !out.contains(&idx) {
                out.push(idx);
                if out.len() == RECENT_LIMIT {
                    break;
                }
            }
        }
        out
    } else {
        let mut scored: Vec<(u32, usize)> = titles
            .iter()
            .enumerate()
            .filter_map(|(idx, title)| {
                let s = super::pinyin_match::match_score(title, &query);
                (s > 0).then_some((s, idx))
            })
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        scored
            .into_iter()
            .map(|(_, idx)| idx)
            .take(SEARCH_LIMIT)
            .collect()
    }
}

/// Command indices whose label matches the query (including pinyin/initials).
/// Literal matches stay in original command order before pinyin/subsequence matches.
pub fn command_rows(labels: &[&str], query: &str) -> Vec<usize> {
    let query = normalize(query);
    if query.is_empty() {
        return (0..labels.len()).collect();
    }
    let mut scored: Vec<(u8, u32, usize)> = labels
        .iter()
        .enumerate()
        .filter_map(|(idx, label)| {
            let s = super::pinyin_match::match_score(label, &query);
            if s == 0 {
                return None;
            }
            let (tier, tier_score) = if s >= 70 { (2, 0) } else { (1, s) };
            Some((tier, tier_score, idx))
        })
        .collect();
    scored.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| a.2.cmp(&b.2))
    });
    scored.into_iter().map(|(_, _, idx)| idx).collect()
}

/// Command indices for the 命令 section. An empty query shows only the preset rows of the mode,
/// so the danger row never appears there; a typed query filters every command.
pub fn command_rows_for(
    labels: &[&str],
    commands: &[PaletteCommand],
    query: &str,
    command_first: bool,
) -> Vec<usize> {
    if !normalize(query).is_empty() {
        return command_rows(labels, query);
    }
    let preset: &[AppCommand] = if command_first {
        &EMPTY_COMMAND_MODE_COMMANDS[..]
    } else {
        &EMPTY_SWITCH_COMMANDS[..]
    };
    preset
        .iter()
        .filter_map(|want| commands.iter().position(|c| same_command(&c.command, want)))
        .collect()
}

/// `AppCommand` holds a payload in `Ext(..)` and is not `PartialEq`, so compare the unit variants
/// the presets use. Anything else (a payload-carrying variant) never equals a preset.
fn same_command(a: &AppCommand, b: &AppCommand) -> bool {
    matches!(
        (a, b),
        (AppCommand::NewNote, AppCommand::NewNote)
            | (AppCommand::SaveNote, AppCommand::SaveNote)
            | (AppCommand::OpenToday, AppCommand::OpenToday)
            | (AppCommand::OpenGraph, AppCommand::OpenGraph)
            | (AppCommand::SplitRight, AppCommand::SplitRight)
            | (AppCommand::ToggleSidebar, AppCommand::ToggleSidebar)
            | (AppCommand::OpenSettings, AppCommand::OpenSettings)
            | (AppCommand::CycleTheme, AppCommand::CycleTheme)
    )
}

/// Muted hint row shown under the list while the query is empty.
pub fn empty_hint(total_commands: usize) -> String {
    crate::t!("palette-empty-hint", count = total_commands)
}

/// Builds the two sections; `command_first` puts 命令 above 最近笔记. Empty sections are dropped.
pub fn build_sections(notes: Vec<usize>, commands: Vec<usize>, command_first: bool) -> Sections {
    let note_section = (
        RECENT_LABEL,
        notes.into_iter().map(Entry::Note).collect::<Vec<_>>(),
    );
    let command_section = (
        COMMAND_LABEL,
        commands.into_iter().map(Entry::Command).collect::<Vec<_>>(),
    );
    let mut out = if command_first {
        vec![command_section, note_section]
    } else {
        vec![note_section, command_section]
    };
    out.retain(|(_, rows)| !rows.is_empty());
    out
}

/// All selectable rows in visual order.
pub fn flatten(sections: &Sections) -> Vec<Entry> {
    sections
        .iter()
        .flat_map(|(_, rows)| rows.iter().copied())
        .collect()
}

/// Child index (headings count as children) of the flattened row `flat`, for scrolling.
pub fn child_index(sections: &Sections, flat: usize) -> usize {
    let mut pos = 0;
    let mut headings = 0;
    for (_, rows) in sections {
        headings += 1;
        if flat < pos + rows.len() {
            return flat + headings;
        }
        pos += rows.len();
    }
    flat + headings
}

/// Moves the selection by one row, wrapping at both ends.
pub fn step(selected: usize, len: usize, down: bool) -> usize {
    if len == 0 {
        return 0;
    }
    let cur = selected.min(len - 1);
    if down {
        (cur + 1) % len
    } else if cur == 0 {
        len - 1
    } else {
        cur - 1
    }
}

fn current_sections(app: &RustdianApp) -> Sections {
    let query = app.palette_query.as_str();
    let titles: Vec<&str> = app.vault.notes.iter().map(|n| n.title.as_str()).collect();
    let notes = note_rows(&titles, &app.vault.open_tabs, query);
    let cmds = commands();
    let labels: Vec<&str> = cmds.iter().map(|c| c.label).collect();
    let command_rows = command_rows_for(&labels, &cmds, query, app.is_command_mode);
    build_sections(notes, command_rows, app.is_command_mode)
}

fn scroll_to_flat(app: &RustdianApp, sections: &Sections, flat: usize) {
    app.palette
        .scroll
        .scroll_to_item(child_index(sections, flat));
}

/// Runs a row (from the keyboard or a click) and closes the palette.
fn run_entry(app: &mut RustdianApp, entry: Entry) {
    match entry {
        Entry::Note(idx) => app.run_command(AppCommand::OpenNote(idx)),
        Entry::Command(ix) => {
            if let Some(item) = commands().into_iter().nth(ix) {
                app.run_command(item.command);
            }
        }
    }
    app.run_command(AppCommand::ClosePalette);
}

/// Creates the palette's query field and subscribes to it. Called once from `RustdianApp::new`.
/// Typing, Enter (Submit) and Escape (Cancel) reach the app through `LineInputEvent`.
pub fn install(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let input = cx.new(|cx| {
        let mut inp = LineInput::new(cx, placeholder());
        inp.set_borderless(true, cx);
        inp
    });
    let sub = cx.subscribe(
        &input,
        |this: &mut RustdianApp, _, ev: &LineInputEvent, cx| {
            match ev {
                LineInputEvent::Changed(text) => {
                    this.palette_query = text.clone();
                    this.palette.selected = 0;
                    this.palette.scroll.scroll_to_item(0);
                }
                LineInputEvent::Submit(_) => {
                    let entries = flatten(&current_sections(this));
                    if let Some(entry) = entries.get(this.palette.selected).copied() {
                        run_entry(this, entry);
                    }
                }
                LineInputEvent::Cancel => this.run_command(AppCommand::ClosePalette),
            }
            cx.notify();
        },
    );
    app.palette.input = Some(input);
    app.palette.subs.push(sub);
}

/// Once per opening: clears the query and its field, and asks for focus for the field.
/// Called from `RustdianApp::render` before the focus step.
pub fn sync_open(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    if !app.show_palette {
        app.palette.was_open = false;
        return;
    }
    if app.palette.was_open {
        return;
    }
    app.palette.was_open = true;
    app.palette.selected = 0;
    app.palette_query.clear();
    app.palette.scroll.scroll_to_item(0);
    if let Some(input) = app.palette.input.clone() {
        input.update(cx, |i, cx| i.set_text("", cx));
    }
    app.want_focus = true;
}

/// Keyboard handling, called first for every key press. Returns true when consumed.
/// Typed text, Backspace, Enter and Escape belong to the query field (`LineInput`).
pub fn handle_key(app: &mut RustdianApp, ev: &KeyDownEvent) -> bool {
    // Closed palette: global shortcuts are the registry's (main.rs).
    if !app.show_palette {
        return false;
    }

    let m = ev.keystroke.modifiers;
    let plain = !m.control && !m.alt && !m.platform;
    let key = ev.keystroke.key.as_str();
    match key {
        "up" | "down" if plain => {
            let sections = current_sections(app);
            let len = flatten(&sections).len();
            if len > 0 {
                let next = step(app.palette.selected, len, key == "down");
                app.palette.selected = next;
                scroll_to_flat(app, &sections, next);
            }
            true
        }
        _ => false,
    }
}

/// A key cap (`kbd`) holding `child`.
fn key_chip(t: &ActiveTheme) -> gpui::Div {
    div()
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
}

fn key_text(text: &str, t: &ActiveTheme) -> AnyElement {
    crate::ui::widgets::kbd(t, text).into_any_element()
}

fn key_icon(name: &str, t: &ActiveTheme) -> AnyElement {
    key_chip(t)
        .child(icon(name, 12.0, t.tx2))
        .into_any_element()
}

fn footer_hint(keys: Vec<AnyElement>, label: &str) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .children(keys)
        .child(label.to_string())
        .into_any_element()
}

fn hint_row(text: &str, t: &ActiveTheme) -> AnyElement {
    div()
        .flex_none()
        .px(px(16.0))
        .py(px(8.0))
        .text_size(px(12.0))
        .text_color(t.tx3)
        .child(text.to_string())
        .into_any_element()
}

fn section_label(label: &str, t: &ActiveTheme) -> AnyElement {
    div()
        .flex_none()
        .px(px(16.0))
        .pt(px(10.0))
        .pb(px(4.0))
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(t.tx3)
        .child(label.to_string())
        .into_any_element()
}

impl RustdianApp {
    /// Quick switcher (Ctrl+K) and command palette (Ctrl+P): a scrim plus the 580px modal.
    pub(crate) fn render_palette_modal(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = self.theme;
        let query = self.palette_query.as_str();
        let sections = current_sections(self);
        let entries = flatten(&sections);
        let selected = self.palette.selected.min(entries.len().saturating_sub(1));
        let cmds = commands();

        let mut rows: Vec<AnyElement> = Vec::new();
        let mut flat = 0usize;
        for (label, items) in &sections {
            rows.push(section_label(&section_heading(label), &t));
            for entry in items {
                rows.push(self.palette_row(cx, &cmds, flat, *entry, flat == selected));
                flat += 1;
            }
        }
        if rows.is_empty() {
            rows.push(
                div()
                    .px(px(16.0))
                    .py(px(24.0))
                    .text_size(px(13.0))
                    .text_color(t.tx3)
                    .child(SharedString::from(crate::t!("palette-no-matches")))
                    .into_any_element(),
            );
        }

        if query.trim().is_empty() {
            rows.push(hint_row(&empty_hint(cmds.len()), &t));
        }

        let field = match &self.palette.input {
            Some(input) => {
                input.update(cx, |i, cx| i.set_theme(t, cx));
                input.clone().into_any_element()
            }
            None => div().into_any_element(),
        };
        let search = div()
            .flex()
            .items_center()
            .gap(px(10.0))
            .h(px(54.0))
            .px(px(16.0))
            .border_b_1()
            .border_color(t.border_subtle)
            .child(icon("search", 18.0, t.tx3))
            .child(div().flex_1().min_w_0().h(px(32.0)).child(field))
            .child(key_text("Esc", &t));

        let list = div()
            .id("palette_list")
            .flex()
            .flex_col()
            .max_h(px(LIST_MAX_HEIGHT))
            .overflow_y_scroll()
            .track_scroll(&self.palette.scroll)
            .pb(px(6.0))
            .children(rows);

        let footer = div()
            .flex()
            .items_center()
            .gap(px(18.0))
            .h(px(38.0))
            .px(px(16.0))
            .border_t_1()
            .border_color(t.border_subtle)
            .bg(t.panel)
            .rounded_b(px(RADIUS_XL - 1.0))
            .text_size(px(11.5))
            .text_color(t.tx3)
            .child(footer_hint(
                vec![key_icon("arrow-up", &t), key_icon("arrow-down", &t)],
                &crate::t!("palette-footer-select"),
            ))
            .child(footer_hint(
                vec![key_icon("corner-down-left", &t)],
                &crate::t!("palette-footer-open"),
            ))
            .child(footer_hint(
                vec![key_text("Esc", &t)],
                &crate::t!("palette-footer-close"),
            ));

        let card = div()
            .flex()
            .flex_col()
            .w(px(580.0))
            .bg(t.elevated)
            .border_1()
            .border_color(t.border_default)
            .rounded(px(RADIUS_XL))
            .shadow(t.shadow_modal())
            .overflow_hidden()
            .font_family(crate::ui::fonts::ui_name())
            .text_size(px(13.0))
            .text_color(t.tx)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(search)
            .child(list)
            .child(footer);

        // `occlude` stops clicks on the scrim from reaching the sidebar and editor below it;
        // `card` stops propagation so clicks inside it do not dismiss the palette.
        crate::ui::widgets::overlay::scrim_shell(
            &t,
            false,
            cx.listener(|this, _, _, cx| {
                this.run_command(AppCommand::ClosePalette);
                cx.notify();
            }),
        )
        .child(
            div()
                .absolute()
                .top(px(110.0))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(card),
        )
    }

    /// One selectable row: icon, label, folder name or shortcut chip.
    fn palette_row(
        &self,
        cx: &mut Context<Self>,
        cmds: &[PaletteCommand],
        flat: usize,
        entry: Entry,
        selected: bool,
    ) -> AnyElement {
        let t = self.theme;
        let danger = t.danger;
        let (icon_name, label, meta, shortcut, is_danger) = match entry {
            Entry::Note(idx) => {
                let Some(note) = self.vault.notes.get(idx) else {
                    return div().into_any_element();
                };
                let folder = folder_key(&note.path)
                    .rsplit('/')
                    .next()
                    .unwrap_or("")
                    .to_string();
                (
                    "file-text",
                    note.title.clone(),
                    folder,
                    String::new(),
                    false,
                )
            }
            Entry::Command(ix) => {
                let Some(item) = cmds.get(ix) else {
                    return div().into_any_element();
                };
                (
                    item.icon,
                    display_label(&item.command).unwrap_or_else(|| item.label.to_string()),
                    String::new(),
                    item.shortcut.to_string(),
                    item.danger,
                )
            }
        };

        let text_color = if is_danger {
            danger
        } else if selected {
            t.ac
        } else {
            t.tx
        };
        let icon_color = if is_danger {
            danger
        } else if selected {
            t.ac
        } else {
            t.tx3
        };
        let meta_color = if selected { t.ac } else { t.tx3 };

        let mut row = crate::ui::widgets::selectable_row(&t, selected)
            .id(ElementId::NamedInteger(
                SharedString::from("palette_row"),
                flat as u64,
            ))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.0))
            .h(px(36.0))
            .ml(px(6.0))
            .mr(px(6.0))
            .px(px(10.0))
            .text_size(px(13.0))
            .text_color(text_color)
            .child(icon(icon_name, 16.0, icon_color))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(label),
            );
        if !meta.is_empty() {
            row = row.child(
                div()
                    .flex_none()
                    .text_size(px(12.0))
                    .text_color(meta_color)
                    .child(meta),
            );
        }
        if !shortcut.is_empty() {
            row = row.child(key_text(&shortcut, &t));
        }

        row.on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| {
                run_entry(this, entry);
                cx.notify();
            }),
        )
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_match_is_case_insensitive() {
        assert!(label_matches("GPUI 笔记", "gpui"));
        assert!(!label_matches("读书笔记", "gpui"));
        assert!(label_matches("anything", ""));
    }

    #[test]
    fn empty_query_lists_open_tabs_first() {
        let titles = ["a", "b", "c", "d"];
        assert_eq!(note_rows(&titles, &[2, 0], ""), vec![2, 0, 1]);
    }

    #[test]
    fn empty_query_is_capped_to_recent_limit() {
        let titles = ["a", "b", "c", "d", "e"];
        assert_eq!(note_rows(&titles, &[], "  ").len(), RECENT_LIMIT);
    }

    #[test]
    fn query_filters_note_titles() {
        let titles = ["Rust notes", "Daily", "rust book"];
        assert_eq!(note_rows(&titles, &[], "RUST"), vec![0, 2]);
    }

    #[test]
    fn command_filter_matches_labels() {
        let labels = ["新建笔记", "切换主题", "主题：墨"];
        assert_eq!(command_rows(&labels, "主题"), vec![1, 2]);
        assert_eq!(command_rows(&labels, "  "), vec![0, 1, 2]);
        assert!(command_rows(&labels, "zzz").is_empty());
    }

    #[test]
    fn step_wraps_at_both_ends() {
        assert_eq!(step(2, 3, true), 0);
        assert_eq!(step(0, 3, false), 2);
        assert_eq!(step(0, 3, true), 1);
        assert_eq!(step(1, 3, false), 0);
        assert_eq!(step(0, 0, true), 0);
    }

    #[test]
    fn section_order_follows_mode() {
        let notes_first = build_sections(vec![0], vec![1], false);
        assert_eq!(notes_first[0].0, RECENT_LABEL);
        assert_eq!(notes_first[1].0, COMMAND_LABEL);
        let commands_first = build_sections(vec![0], vec![1], true);
        assert_eq!(commands_first[0].0, COMMAND_LABEL);
        assert_eq!(commands_first[1].0, RECENT_LABEL);
    }

    #[test]
    fn empty_sections_are_dropped() {
        let sections = build_sections(vec![], vec![3], false);
        assert_eq!(sections.len(), 1);
        assert_eq!(flatten(&sections), vec![Entry::Command(3)]);
        assert!(build_sections(vec![], vec![], true).is_empty());
    }

    #[test]
    fn child_index_counts_headings() {
        let sections = build_sections(vec![5, 6], vec![9], false);
        // Children: heading, note 5, note 6, heading, command 9.
        assert_eq!(child_index(&sections, 0), 1);
        assert_eq!(child_index(&sections, 1), 2);
        assert_eq!(child_index(&sections, 2), 4);
    }

    fn labels_of(list: &[PaletteCommand]) -> Vec<&'static str> {
        list.iter().map(|c| c.label).collect()
    }

    #[test]
    fn empty_switch_mode_lists_four_core_commands() {
        let cmds = commands();
        let labels = labels_of(&cmds);
        let got: Vec<usize> = command_rows_for(&labels, &cmds, "", false);
        assert_eq!(got.len(), 4, "{got:?}");
        for (row, want) in got.iter().zip(EMPTY_SWITCH_COMMANDS.iter()) {
            assert!(
                same_command(&cmds[*row].command, want),
                "preset row {row} is {}",
                cmds[*row].label
            );
        }
    }

    #[test]
    fn empty_command_mode_lists_eight_useful_commands() {
        let cmds = commands();
        let labels = labels_of(&cmds);
        let got: Vec<usize> = command_rows_for(&labels, &cmds, "  ", true);
        assert_eq!(got.len(), 8);
        for (row, want) in got.iter().zip(EMPTY_COMMAND_MODE_COMMANDS.iter()) {
            assert!(
                same_command(&cmds[*row].command, want),
                "preset row {row} is {}",
                cmds[*row].label
            );
        }
    }

    #[test]
    fn empty_state_never_shows_danger_row() {
        let cmds = commands();
        let labels = labels_of(&cmds);
        for command_first in [false, true] {
            let rows = command_rows_for(&labels, &cmds, "", command_first);
            assert!(rows.iter().all(|&i| !cmds[i].danger));
        }
    }

    #[test]
    fn typed_query_searches_all_commands_including_danger() {
        let cmds = commands();
        let labels = labels_of(&cmds);
        // Other modules add rows (files, sync), so keep only the danger row of this label.
        let danger: Vec<usize> = command_rows_for(&labels, &cmds, "删除当前笔记", false)
            .into_iter()
            .filter(|&i| cmds[i].danger)
            .collect();
        assert_eq!(danger.len(), 1);
        assert!(cmds[danger[0]].danger);
        assert_eq!(command_rows_for(&labels, &cmds, "主题", false).len(), 6);
        assert_eq!(command_rows_for(&labels, &cmds, "主题", true).len(), 6);
    }

    #[test]
    fn preset_rows_exist_in_command_table() {
        let cmds = commands();
        for want in EMPTY_SWITCH_COMMANDS
            .iter()
            .chain(EMPTY_COMMAND_MODE_COMMANDS.iter())
        {
            assert!(
                cmds.iter().any(|c| same_command(&c.command, want)),
                "missing preset row"
            );
        }
    }

    #[test]
    fn split_commands_are_listed_by_direction() {
        let cmds = commands();
        let labels = labels_of(&cmds);
        assert!(labels.contains(&"向右拆分"));
        assert!(labels.contains(&"向下拆分"));
        assert!(labels.contains(&"关闭分屏"));
        assert!(!labels.contains(&"切换分屏"));
    }

    #[test]
    fn hint_reports_real_command_count() {
        // The table grows as feature modules add rows, so compare with the live count.
        let n = commands().len();
        assert!(n >= 17);
        assert_eq!(
            empty_hint(n),
            format!("输入以搜索全部 {n} 条命令和所有笔记")
        );
    }

    #[test]
    fn command_table_has_one_danger_row() {
        let list = commands();
        assert_eq!(list.iter().filter(|c| c.danger).count(), 1);
        assert!(list.iter().all(|c| !c.label.is_empty()));
    }

    #[test]
    fn delete_note_appears_once_as_the_danger_row() {
        let list = commands();
        let rows: Vec<&PaletteCommand> =
            list.iter().filter(|c| c.label == "删除当前笔记").collect();
        assert_eq!(rows.len(), 1);
        assert!(rows[0].danger);
    }

    #[test]
    fn pinyin_matches_notes_and_commands() {
        let titles = ["项目周报", "日记", "Rust 笔记"];
        assert_eq!(note_rows(&titles, &[], "rj"), vec![1]);
        assert_eq!(note_rows(&titles, &[], "riji"), vec![1]);
        assert_eq!(note_rows(&titles, &[], "xmzb"), vec![0]);

        let cmds = commands();
        let labels = labels_of(&cmds);
        let tb = command_rows(&labels, "tb");
        assert!(tb.iter().any(|&i| labels[i].contains("同步")));
        let tongbu = command_rows(&labels, "tongbu");
        assert!(tongbu.iter().any(|&i| labels[i].contains("同步")));
    }

    /// The point of `display_label`: with the UI in English no built-in row is Chinese.
    ///
    /// Rows contributed by feature modules (`ui/ext.rs`) are not covered yet; they need their own
    /// Fluent keys, see scripts/i18n-baseline.json.
    #[test]
    fn built_in_rows_have_no_cjk_in_english() {
        crate::i18n::with_locale(crate::i18n::LOCALE_EN_US, || {
            let mut checked = 0;
            for item in commands() {
                // A module row has no entry in `display_label`, and its label is still a literal.
                let Some(shown) = display_label(&item.command) else {
                    continue;
                };
                assert!(
                    !shown
                        .chars()
                        .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)),
                    "row {shown:?} (label {:?}) is Chinese in English",
                    item.label
                );
                checked += 1;
            }
            assert!(
                checked >= 32,
                "every built-in row must be localized, got {checked}"
            );

            for label in [RECENT_LABEL, COMMAND_LABEL] {
                let shown = section_heading(label);
                assert!(
                    !shown
                        .chars()
                        .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)),
                    "section {label:?} shows {shown:?} in English"
                );
            }
        });
    }
}
