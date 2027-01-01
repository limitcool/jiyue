#![allow(dead_code)]
use gpui::{BoxShadow, Hsla, Rgba, point, px};

#[path = "theme_tokens.rs"]
pub mod theme_tokens;
pub use theme_tokens::*;

/// Editor typography & behavior defaults.
pub const BASE_FONT_SIZE: f32 = 16.0;
pub const FONT_UI_SMALL: f32 = FONT_BASE;
pub const FONT_UI_MEDIUM: f32 = 15.0;
pub const LINE_HEIGHT_NORMAL: f32 = 1.5;

/// Gap between an icon and its label in rows, menus and buttons.
pub const ICON_GAP: f32 = 8.0;
/// Gap between an icon and its label in compact chips, breadcrumbs and tab-like controls.
pub const ICON_GAP_TIGHT: f32 = 6.0;

pub const TAB_SIZE: usize = 4;
pub const READABLE_LINE_LENGTH: bool = true;
pub const SHOW_LINE_NUMBER: bool = true;
pub const FOLD_HEADING: bool = true;
pub const AUTO_PAIR_MARKDOWN: bool = true;
pub const AUTO_PAIR_BRACKETS: bool = true;
pub const VIM_MODE: bool = false;
pub const LIVE_PREVIEW: bool = true;

/// Packs a colour as 0xRRGGBBAA (same layout as `gpui::rgba`), usable in const context.
pub const fn argb(hex_rrggbbaa: u32) -> Rgba {
    Rgba {
        r: ((hex_rrggbbaa >> 24) & 0xff) as f32 / 255.0,
        g: ((hex_rrggbbaa >> 16) & 0xff) as f32 / 255.0,
        b: ((hex_rrggbbaa >> 8) & 0xff) as f32 / 255.0,
        a: (hex_rrggbbaa & 0xff) as f32 / 255.0,
    }
}

/// Whether the app follows the OS appearance or locks to Light / Dark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppearanceMode {
    System,
    Light,
    #[default]
    Dark,
}

impl AppearanceMode {
    pub fn all() -> [AppearanceMode; 3] {
        [
            AppearanceMode::System,
            AppearanceMode::Light,
            AppearanceMode::Dark,
        ]
    }

    pub fn as_str(self) -> &'static str {
        match self {
            AppearanceMode::System => "system",
            AppearanceMode::Light => "light",
            AppearanceMode::Dark => "dark",
        }
    }

    pub fn from_name(name: &str) -> Self {
        match name.trim().to_ascii_lowercase().as_str() {
            "system" => AppearanceMode::System,
            "light" => AppearanceMode::Light,
            _ => AppearanceMode::Dark,
        }
    }
}

/// The five approved themes, in the order shown in the design.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeKind {
    Paper,
    Ink,
    Moss,
    Graphite,
    Fog,
}

impl ThemeKind {
    pub fn all() -> [ThemeKind; 5] {
        [
            ThemeKind::Paper,
            ThemeKind::Ink,
            ThemeKind::Moss,
            ThemeKind::Graphite,
            ThemeKind::Fog,
        ]
    }

    pub fn light_themes() -> [ThemeKind; 2] {
        [ThemeKind::Paper, ThemeKind::Fog]
    }

    pub fn dark_themes() -> [ThemeKind; 3] {
        [ThemeKind::Ink, ThemeKind::Moss, ThemeKind::Graphite]
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ThemeKind::Paper => "paper",
            ThemeKind::Ink => "ink",
            ThemeKind::Moss => "moss",
            ThemeKind::Graphite => "graphite",
            ThemeKind::Fog => "fog",
        }
    }

    pub fn name_zh(self) -> &'static str {
        match self {
            ThemeKind::Paper => "纸",
            ThemeKind::Ink => "墨",
            ThemeKind::Moss => "苔",
            ThemeKind::Graphite => "石墨",
            ThemeKind::Fog => "雾",
        }
    }

    pub fn localized_name(self) -> String {
        match self {
            ThemeKind::Paper => crate::t!("theme-paper"),
            ThemeKind::Ink => crate::t!("theme-ink"),
            ThemeKind::Moss => crate::t!("theme-moss"),
            ThemeKind::Graphite => crate::t!("theme-graphite"),
            ThemeKind::Fog => crate::t!("theme-fog"),
        }
    }

    /// Parses a command line theme name (`ink`, `fog`, `paper`, `moss`, `graphite`).
    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "paper" => Some(ThemeKind::Paper),
            "ink" => Some(ThemeKind::Ink),
            "moss" => Some(ThemeKind::Moss),
            "graphite" => Some(ThemeKind::Graphite),
            "fog" => Some(ThemeKind::Fog),
            _ => None,
        }
    }

    /// The next theme in `ThemeKind::all()` order (wraps around).
    pub fn next(self) -> Self {
        let all = Self::all();
        let pos = all.iter().position(|&k| k == self).unwrap_or(0);
        all[(pos + 1) % all.len()]
    }

    pub fn is_dark(self) -> bool {
        matches!(self, ThemeKind::Ink | ThemeKind::Moss | ThemeKind::Graphite)
    }

    fn tokens(self) -> &'static SsotTokens {
        match self {
            ThemeKind::Paper => &PAPER,
            ThemeKind::Ink => &INK,
            ThemeKind::Moss => &MOSS,
            ThemeKind::Graphite => &GRAPHITE,
            ThemeKind::Fog => &FOG,
        }
    }
}

/// Three selectable interface styles, orthogonal to `ThemeKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum UiStyle {
    #[default]
    PaperFloat,
    Minimal,
    Classic,
}

/// Pure visual chrome metrics derived from `UiStyle` so rendering has no scattered special cases.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiChromeMetrics {
    pub floating_sheet: bool,
    pub floating_sidebar: bool,
    pub hide_activity_bar: bool,
    pub soft_dividers: bool,
    pub bottom_mode_pill: bool,
    pub header_mode_segment: bool,
    pub borderless_blocks: bool,
    pub hanging_heading_hash: bool,
}

impl UiStyle {
    pub fn all() -> [UiStyle; 3] {
        [UiStyle::PaperFloat, UiStyle::Minimal, UiStyle::Classic]
    }

    pub fn as_str(self) -> &'static str {
        match self {
            UiStyle::PaperFloat => "paper_float",
            UiStyle::Minimal => "minimal",
            UiStyle::Classic => "classic",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "paper_float" => Some(UiStyle::PaperFloat),
            "minimal" => Some(UiStyle::Minimal),
            "classic" => Some(UiStyle::Classic),
            _ => None,
        }
    }

    pub fn next(self) -> Self {
        let all = Self::all();
        let pos = all.iter().position(|&s| s == self).unwrap_or(0);
        all[(pos + 1) % all.len()]
    }

    pub fn localized_name(self) -> String {
        match self {
            UiStyle::PaperFloat => crate::t!("ui-style-paper-float"),
            UiStyle::Minimal => crate::t!("ui-style-minimal"),
            UiStyle::Classic => crate::t!("ui-style-classic"),
        }
    }

    pub fn localized_desc(self) -> String {
        match self {
            UiStyle::PaperFloat => crate::t!("ui-style-paper-float-desc"),
            UiStyle::Minimal => crate::t!("ui-style-minimal-desc"),
            UiStyle::Classic => crate::t!("ui-style-classic-desc"),
        }
    }

    pub const fn metrics(self) -> UiChromeMetrics {
        match self {
            UiStyle::PaperFloat => UiChromeMetrics {
                floating_sheet: true,
                floating_sidebar: false,
                hide_activity_bar: false,
                soft_dividers: true,
                bottom_mode_pill: false,
                header_mode_segment: true,
                borderless_blocks: true,
                hanging_heading_hash: true,
            },
            UiStyle::Minimal => UiChromeMetrics {
                floating_sheet: true,
                floating_sidebar: true,
                hide_activity_bar: true,
                soft_dividers: true,
                bottom_mode_pill: false,
                header_mode_segment: true,
                borderless_blocks: true,
                hanging_heading_hash: true,
            },
            UiStyle::Classic => UiChromeMetrics {
                floating_sheet: false,
                floating_sidebar: false,
                hide_activity_bar: false,
                soft_dividers: false,
                bottom_mode_pill: true,
                header_mode_segment: false,
                borderless_blocks: false,
                hanging_heading_hash: false,
            },
        }
    }
}

static CURRENT_UI_STYLE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Records the active UI style globally so live editor rendering stays in sync.
pub fn set_current_ui_style(style: UiStyle) {
    let code = match style {
        UiStyle::PaperFloat => 0,
        UiStyle::Minimal => 1,
        UiStyle::Classic => 2,
    };
    CURRENT_UI_STYLE.store(code, std::sync::atomic::Ordering::Relaxed);
}

/// Returns the active UI style recorded by the window.
pub fn current_ui_style() -> UiStyle {
    match CURRENT_UI_STYLE.load(std::sync::atomic::Ordering::Relaxed) {
        1 => UiStyle::Minimal,
        2 => UiStyle::Classic,
        _ => UiStyle::PaperFloat,
    }
}

static CURRENT_THEME: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(1);

/// Records the active window theme globally so newly created controls stay in sync.
pub fn set_current_theme(kind: ThemeKind) {
    let code = match kind {
        ThemeKind::Paper => 0,
        ThemeKind::Ink => 1,
        ThemeKind::Moss => 2,
        ThemeKind::Graphite => 3,
        ThemeKind::Fog => 4,
    };
    CURRENT_THEME.store(code, std::sync::atomic::Ordering::Relaxed);
}

/// Returns the active theme recorded by the window.
pub fn current_theme() -> ActiveTheme {
    let kind = match CURRENT_THEME.load(std::sync::atomic::Ordering::Relaxed) {
        0 => ThemeKind::Paper,
        2 => ThemeKind::Moss,
        3 => ThemeKind::Graphite,
        4 => ThemeKind::Fog,
        _ => ThemeKind::Ink,
    };
    ActiveTheme::from_kind(kind)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Dark,
    Light,
}

/// The active theme. Exposes both the unified SSOT semantic tokens and backward-compatible
/// short field names (`chrome`/`sheet`/`raised`/`line`/`tx`/`ac`) for existing call sites.
#[derive(Debug, Clone, Copy)]
pub struct ActiveTheme {
    pub kind: ThemeKind,
    pub mode: ThemeMode,

    // Legacy / short aliases (DO NOT use `raised`, `line`, `st`, `selected` in app UI chrome —
    // enforced by `scripts/check-ui-ssot.py`. Reserved for document canvas & syntax highlighters;
    // app chrome must use `elevated`/`surface`/`border_default`/`border_subtle`/`danger`/`ac_soft`.)
    pub chrome: Rgba,
    pub sheet: Rgba,
    pub raised: Rgba,
    pub hover: Rgba,
    pub active: Rgba,
    pub line: Rgba,
    pub line_soft: Rgba,
    pub tx: Rgba,
    pub tx2: Rgba,
    pub tx3: Rgba,
    pub ac: Rgba,
    pub ac_hover: Rgba,
    pub ac_soft: Rgba,
    pub ac_on: Rgba,
    pub ac_line: Rgba,
    pub sel: Rgba,
    pub ok: Rgba,
    pub ok_soft: Rgba,
    pub warn: Rgba,
    pub warn_soft: Rgba,
    pub danger: Rgba,
    pub danger_soft: Rgba,
    pub kw: Rgba,
    pub st: Rgba,
    pub func: Rgba,
    pub cm: Rgba,
    pub ty: Rgba,

    // SSOT semantic slots
    pub canvas: Rgba,
    pub panel: Rgba,
    pub surface: Rgba,
    pub elevated: Rgba,
    pub selected: Rgba,
    pub scrim: Rgba,
    pub border_subtle: Rgba,
    pub border_default: Rgba,
    pub border_strong: Rgba,
    pub border_focus: Rgba,
    pub border_hover: Rgba,
    pub input_bg: Rgba,
    pub control_bg: Rgba,
    pub ac_light: Rgba,
    pub ac_ring: Rgba,
    pub danger_ring: Rgba,
    pub fg_primary: Rgba,
    pub fg_secondary: Rgba,
    pub fg_muted: Rgba,
    pub fg_disabled: Rgba,

    pub base_00: u32,
    pub base_05: u32,
    pub base_10: u32,
    pub base_20: u32,
    pub base_25: u32,
    pub base_30: u32,
    pub base_35: u32,
    pub base_50: u32,
    pub base_70: u32,
    pub base_100: u32,
    pub accent: u32,
}

/// Composites a (possibly translucent) foreground over an opaque background.
fn over(fg: Rgba, bg: Rgba) -> Rgba {
    Rgba {
        r: fg.r * fg.a + bg.r * (1.0 - fg.a),
        g: fg.g * fg.a + bg.g * (1.0 - fg.a),
        b: fg.b * fg.a + bg.b * (1.0 - fg.a),
        a: 1.0,
    }
}

/// Flattens an opaque-equivalent colour to 0xRRGGBB.
fn to_rgb_u32(c: Rgba) -> u32 {
    let ch = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u32;
    (ch(c.r) << 16) | (ch(c.g) << 8) | ch(c.b)
}

impl ActiveTheme {
    pub fn from_kind(kind: ThemeKind) -> Self {
        let p = kind.tokens();
        let c = argb;
        let canvas = c(p.canvas);
        let panel = c(p.panel);
        let surface = c(p.surface);
        let elevated = c(p.elevated);
        let hover = c(p.hover);
        let active = c(p.active);
        let selected = c(p.selected);
        let scrim = c(p.scrim);
        let border_subtle = c(p.border_subtle);
        let border_default = c(p.border_default);
        let border_strong = c(p.border_strong);
        let border_focus = c(p.border_focus);
        let fg_primary = c(p.fg_primary);
        let fg_secondary = c(p.fg_secondary);
        let fg_muted = c(p.fg_muted);
        let fg_disabled = c(p.fg_disabled);
        let ac = c(p.accent_default);
        let ac_hover = c(p.accent_hover);
        let ac_soft = c(p.accent_soft);
        let ac_on = c(p.accent_on_accent);
        let ac_line = Rgba {
            a: 0x47 as f32 / 255.0,
            ..ac
        };
        let is_dark = kind.is_dark();
        let danger = c(p.status_danger);
        let input_bg = if is_dark {
            over(
                Rgba {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 0.28,
                },
                surface,
            )
        } else {
            over(Rgba { a: 0.26, ..canvas }, surface)
        };
        let control_bg = elevated;
        let border_hover = Rgba {
            a: (border_default.a * 1.65).min(if is_dark { 0.28 } else { 0.32 }),
            ..border_default
        };
        let ac_light = over(
            Rgba {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 0.14,
            },
            ac,
        );
        let ac_ring = Rgba {
            a: if is_dark { 0.34 } else { 0.24 },
            ..ac
        };
        let danger_ring = Rgba { a: 0.24, ..danger };

        Self {
            kind,
            mode: if is_dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            },
            chrome: canvas,
            sheet: surface,
            raised: elevated,
            hover,
            active,
            line: border_default,
            line_soft: border_subtle,
            tx: fg_primary,
            tx2: fg_secondary,
            tx3: fg_muted,
            ac,
            ac_hover,
            ac_soft,
            ac_on,
            ac_line,
            sel: selected,
            ok: c(p.status_ok),
            ok_soft: c(p.status_ok_soft),
            warn: c(p.status_warn),
            warn_soft: c(p.status_warn_soft),
            danger: c(p.status_danger),
            danger_soft: c(p.status_danger_soft),
            kw: c(p.syntax_keyword),
            st: c(p.syntax_string),
            func: c(p.syntax_function),
            cm: c(p.syntax_comment),
            ty: c(p.syntax_type),
            canvas,
            panel,
            surface,
            elevated,
            selected,
            scrim,
            border_subtle,
            border_default,
            border_strong,
            border_focus,
            border_hover,
            input_bg,
            control_bg,
            ac_light,
            ac_ring,
            danger_ring,
            fg_primary,
            fg_secondary,
            fg_muted,
            fg_disabled,
            base_00: to_rgb_u32(surface),
            base_05: to_rgb_u32(elevated),
            base_10: to_rgb_u32(over(active, surface)),
            base_20: to_rgb_u32(panel),
            base_25: to_rgb_u32(over(hover, panel)),
            base_30: to_rgb_u32(over(border_default, surface)),
            base_35: to_rgb_u32(over(hover, surface)),
            base_50: to_rgb_u32(fg_muted),
            base_70: to_rgb_u32(fg_secondary),
            base_100: to_rgb_u32(fg_primary),
            accent: to_rgb_u32(ac),
        }
    }

    /// Dark default (Ink).
    pub fn dark() -> Self {
        Self::from_kind(ThemeKind::Ink)
    }

    /// Light default (Fog).
    pub fn light() -> Self {
        Self::from_kind(ThemeKind::Fog)
    }

    #[inline]
    pub fn bg_editor(&self) -> Rgba {
        self.surface
    }
    #[inline]
    pub fn bg_sidebar(&self) -> Rgba {
        self.panel
    }
    #[inline]
    pub fn bg_card(&self) -> Rgba {
        self.elevated
    }
    #[inline]
    pub fn bg_hover(&self) -> Rgba {
        self.hover
    }
    #[inline]
    pub fn border(&self) -> Rgba {
        self.border_default
    }
    #[inline]
    pub fn text(&self) -> Rgba {
        self.fg_primary
    }
    #[inline]
    pub fn text_muted(&self) -> Rgba {
        self.fg_secondary
    }
    #[inline]
    pub fn text_faint(&self) -> Rgba {
        self.fg_muted
    }
    #[inline]
    pub fn accent_color(&self) -> Rgba {
        self.ac
    }

    /// Theme-aware ambient shadow tint: warm brown ink on Paper, cool slate on Fog, black on dark themes.
    fn shadow_ink(&self, alpha: f32) -> Hsla {
        let base = match self.kind {
            ThemeKind::Paper => Rgba {
                r: 0.17,
                g: 0.14,
                b: 0.09,
                a: alpha,
            },
            ThemeKind::Fog => Rgba {
                r: 0.06,
                g: 0.11,
                b: 0.23,
                a: alpha,
            },
            ThemeKind::Ink | ThemeKind::Moss | ThemeKind::Graphite => Rgba {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: alpha,
            },
        };
        base.into()
    }

    /// Subtle elevation for buttons, chips, segmented active tabs, toggles, and keycaps.
    pub fn shadow_control(&self) -> Vec<BoxShadow> {
        if self.mode == ThemeMode::Dark {
            vec![
                BoxShadow {
                    color: self.shadow_ink(0.35),
                    offset: point(px(0.0), px(1.0)),
                    blur_radius: px(2.5),
                    spread_radius: px(0.0),
                    inset: false,
                },
                BoxShadow {
                    color: Rgba {
                        r: 1.0,
                        g: 1.0,
                        b: 1.0,
                        a: 0.04,
                    }
                    .into(),
                    offset: point(px(0.0), px(0.0)),
                    blur_radius: px(0.0),
                    spread_radius: px(0.5),
                    inset: false,
                },
            ]
        } else {
            vec![
                BoxShadow {
                    color: self.shadow_ink(0.06),
                    offset: point(px(0.0), px(1.0)),
                    blur_radius: px(2.0),
                    spread_radius: px(0.0),
                    inset: false,
                },
                BoxShadow {
                    color: self.shadow_ink(0.05),
                    offset: point(px(0.0), px(0.5)),
                    blur_radius: px(0.5),
                    spread_radius: px(0.0),
                    inset: false,
                },
            ]
        }
    }

    /// Accent-tinted lift for primary CTA buttons.
    pub fn shadow_primary_btn(&self) -> Vec<BoxShadow> {
        let (ink_a, ac_a, blur1, blur2) = if self.mode == ThemeMode::Dark {
            (0.45, 0.20, 3.0, 8.0)
        } else {
            (0.12, 0.22, 2.0, 7.0)
        };
        vec![
            BoxShadow {
                color: self.shadow_ink(ink_a),
                offset: point(px(0.0), px(1.0)),
                blur_radius: px(blur1),
                spread_radius: px(0.0),
                inset: false,
            },
            BoxShadow {
                color: Rgba { a: ac_a, ..self.ac }.into(),
                offset: point(px(0.0), px(2.0)),
                blur_radius: px(blur2),
                spread_radius: px(0.0),
                inset: false,
            },
        ]
    }

    /// Dual-layer soft shadow for cards, floating paper sheets, and floating sidebars.
    pub fn shadow_card(&self) -> Vec<BoxShadow> {
        if self.mode == ThemeMode::Dark {
            vec![
                BoxShadow {
                    color: self.shadow_ink(0.32),
                    offset: point(px(0.0), px(2.0)),
                    blur_radius: px(6.0),
                    spread_radius: px(0.0),
                    inset: false,
                },
                BoxShadow {
                    color: self.shadow_ink(0.24),
                    offset: point(px(0.0), px(8.0)),
                    blur_radius: px(22.0),
                    spread_radius: px(0.0),
                    inset: false,
                },
            ]
        } else {
            vec![
                BoxShadow {
                    color: self.shadow_ink(0.04),
                    offset: point(px(0.0), px(1.0)),
                    blur_radius: px(2.0),
                    spread_radius: px(0.0),
                    inset: false,
                },
                BoxShadow {
                    color: self.shadow_ink(0.06),
                    offset: point(px(0.0), px(4.0)),
                    blur_radius: px(14.0),
                    spread_radius: px(0.0),
                    inset: false,
                },
            ]
        }
    }

    /// Floating popover shadow for dropdowns, tooltips, context menus, and floating toolbars.
    pub fn shadow_popover(&self) -> Vec<BoxShadow> {
        if self.mode == ThemeMode::Dark {
            vec![
                BoxShadow {
                    color: self.shadow_ink(0.45),
                    offset: point(px(0.0), px(4.0)),
                    blur_radius: px(10.0),
                    spread_radius: px(0.0),
                    inset: false,
                },
                BoxShadow {
                    color: self.shadow_ink(0.42),
                    offset: point(px(0.0), px(14.0)),
                    blur_radius: px(32.0),
                    spread_radius: px(0.0),
                    inset: false,
                },
            ]
        } else {
            vec![
                BoxShadow {
                    color: self.shadow_ink(0.06),
                    offset: point(px(0.0), px(2.0)),
                    blur_radius: px(4.0),
                    spread_radius: px(0.0),
                    inset: false,
                },
                BoxShadow {
                    color: self.shadow_ink(0.11),
                    offset: point(px(0.0), px(10.0)),
                    blur_radius: px(26.0),
                    spread_radius: px(0.0),
                    inset: false,
                },
            ]
        }
    }

    /// Deep ambient shadow for modal dialogs and the command palette.
    pub fn shadow_modal(&self) -> Vec<BoxShadow> {
        if self.mode == ThemeMode::Dark {
            vec![
                BoxShadow {
                    color: self.shadow_ink(0.52),
                    offset: point(px(0.0), px(8.0)),
                    blur_radius: px(16.0),
                    spread_radius: px(0.0),
                    inset: false,
                },
                BoxShadow {
                    color: self.shadow_ink(0.55),
                    offset: point(px(0.0), px(24.0)),
                    blur_radius: px(56.0),
                    spread_radius: px(0.0),
                    inset: false,
                },
            ]
        } else {
            vec![
                BoxShadow {
                    color: self.shadow_ink(0.08),
                    offset: point(px(0.0), px(4.0)),
                    blur_radius: px(10.0),
                    spread_radius: px(0.0),
                    inset: false,
                },
                BoxShadow {
                    color: self.shadow_ink(0.16),
                    offset: point(px(0.0), px(20.0)),
                    blur_radius: px(48.0),
                    spread_radius: px(0.0),
                    inset: false,
                },
            ]
        }
    }

    /// Returns `c` with its alpha channel set to `a` (clamped to `0.0..=1.0`).
    #[inline]
    pub fn with_alpha(c: Rgba, a: f32) -> Rgba {
        Rgba {
            a: a.clamp(0.0, 1.0),
            ..c
        }
    }

    /// Table header background across all 5 themes (~5.5% adaptive tint).
    #[inline]
    pub fn table_header_bg(&self) -> Rgba {
        self.hover
    }

    /// Alternating table row tint (~2.5% adaptive tint, 45% of `table_header_bg`).
    #[inline]
    pub fn table_zebra_bg(&self) -> Rgba {
        Self::with_alpha(self.hover, self.hover.a * 0.45)
    }

    /// Crisp 3px focus halo paired with a hairline contact shadow for focused inputs and selects.
    pub fn focus_ring(&self, error: bool) -> Vec<BoxShadow> {
        let ring = if error {
            self.danger_ring
        } else {
            self.ac_ring
        };
        let contact_a = if self.mode == ThemeMode::Dark {
            0.35
        } else {
            0.05
        };
        vec![
            BoxShadow {
                color: ring.into(),
                offset: point(px(0.0), px(0.0)),
                blur_radius: px(0.0),
                spread_radius: px(3.0),
                inset: false,
            },
            BoxShadow {
                color: self.shadow_ink(contact_a),
                offset: point(px(0.0), px(1.0)),
                blur_radius: px(2.0),
                spread_radius: px(0.0),
                inset: false,
            },
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG relative luminance of an opaque colour.
    fn luminance(c: Rgba) -> f32 {
        let lin = |v: f32| {
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
    }

    /// WCAG contrast ratio of `fg` over the theme's sheet colour (translucent fg is blended first).
    fn contrast_on_sheet(fg: Rgba, sheet: Rgba) -> f32 {
        let a = luminance(over(fg, sheet));
        let b = luminance(sheet);
        let (hi, lo) = if a > b { (a, b) } else { (b, a) };
        (hi + 0.05) / (lo + 0.05)
    }

    #[test]
    fn radius_tokens_are_ordered_and_icon_gaps_are_shared() {
        const { assert!(RADIUS_S < RADIUS_M && RADIUS_M < RADIUS_L && RADIUS_L < RADIUS_PILL) };
        assert_eq!(
            (RADIUS_S, RADIUS_M, RADIUS_L, RADIUS_XL),
            (4.0, 6.0, 10.0, 12.0)
        );
        assert_eq!(
            (
                ACTIVITY_BAR_WIDTH,
                SIDEBAR_WIDTH,
                RIGHT_PANEL_WIDTH,
                HEADER_HEIGHT,
                STATUSBAR_HEIGHT,
                ROW_HEIGHT
            ),
            (42.0, 236.0, 264.0, 38.0, 24.0, 28.0)
        );
        const { assert!(ICON_GAP_TIGHT < ICON_GAP) };
        assert_eq!(ICON_SIZE, 16.0);
    }

    #[test]
    fn every_theme_builds() {
        for kind in ThemeKind::all() {
            let t = ActiveTheme::from_kind(kind);
            assert_eq!(t.kind, kind);
            assert!(!kind.name_zh().is_empty());
            let expected = if kind.is_dark() {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            };
            assert_eq!(t.mode, expected, "mode mismatch for {:?}", kind);
            assert!(t.tx.a > 0.99, "text token must be opaque for {:?}", kind);
            assert!(t.warn.a > 0.99, "warn token must be opaque for {:?}", kind);
            assert!(
                t.danger.a > 0.99,
                "danger token must be opaque for {:?}",
                kind
            );
            assert!(
                t.fg_disabled.a > 0.99,
                "disabled token must be opaque for {:?}",
                kind
            );
            assert!(
                t.scrim.a > 0.2,
                "scrim token must be non-empty for {:?}",
                kind
            );
        }
        assert_eq!(ActiveTheme::dark().kind, ThemeKind::Ink);
        assert_eq!(ActiveTheme::light().kind, ThemeKind::Fog);
    }

    #[test]
    fn text_contrast_on_sheet() {
        for kind in ThemeKind::all() {
            let t = ActiveTheme::from_kind(kind);
            let tx = contrast_on_sheet(t.tx, t.sheet);
            let tx2 = contrast_on_sheet(t.tx2, t.sheet);
            let tx3 = contrast_on_sheet(t.tx3, t.sheet);
            let ac = contrast_on_sheet(t.ac, t.sheet);
            println!(
                "{} ({:?}): tx {:.2}  tx2 {:.2}  tx3 {:.2}  ac {:.2}",
                kind.name_zh(),
                kind,
                tx,
                tx2,
                tx3,
                ac
            );
            assert!(tx >= 7.0, "tx on sheet {:.2} < 7.0 for {:?}", tx, kind);
            assert!(tx2 >= 4.5, "tx2 on sheet {:.2} < 4.5 for {:?}", tx2, kind);
            assert!(ac >= 3.0, "ac on sheet {:.2} < 3.0 for {:?}", ac, kind);
        }
    }

    #[test]
    fn elevation_shadows_and_surface_tokens_are_valid() {
        for kind in ThemeKind::all() {
            let t = ActiveTheme::from_kind(kind);
            assert!(
                t.input_bg.a > 0.99,
                "input_bg must be opaque for {:?}",
                kind
            );
            assert!(
                t.control_bg.a > 0.99,
                "control_bg must be opaque for {:?}",
                kind
            );
            assert!(
                t.ac_light.a > 0.99,
                "ac_light must be opaque for {:?}",
                kind
            );
            assert!(
                t.ac_ring.a > 0.1 && t.ac_ring.a < 0.6,
                "ac_ring must be translucent for {:?}",
                kind
            );
            assert!(
                t.danger_ring.a > 0.1 && t.danger_ring.a < 0.6,
                "danger_ring must be translucent for {:?}",
                kind
            );
            assert!(!t.shadow_control().is_empty());
            assert!(!t.shadow_primary_btn().is_empty());
            assert!(!t.shadow_card().is_empty());
            assert!(!t.shadow_popover().is_empty());
            assert!(!t.shadow_modal().is_empty());
            assert!(!t.focus_ring(false).is_empty());
            assert!(!t.focus_ring(true).is_empty());
            assert!(t.table_zebra_bg().a > 0.0 && t.table_zebra_bg().a < t.table_header_bg().a);
        }
    }
}
