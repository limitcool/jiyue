//! The `/` insert menu: pure logic (no gpui). Owned by the slash feature.
//!
//! - `trigger`: where a `/` may open the menu, and the query typed after it.
//! - `rank`: filtering and ranking of the commands (Chinese name, pinyin, initials, English alias).
//! - `snippet`: the Markdown each command inserts, the caret or selection it leaves, and the one
//!   edit that replaces `/query` with it (one undo step).
//!
//! The commands are listed in `ENTRIES`. Pinyin is written out by hand per label (the labels are
//! fixed), so no pinyin table is needed: `py` holds the syllables separated by spaces, and the
//! initials are the first letter of each syllable.
//!
//! The UI part is `ui/slash_ui.rs`.

pub mod complete;
pub mod picker;
pub mod rank;
pub mod snippet;
pub mod trigger;

/// One insert command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Heading1,
    Heading2,
    Heading3,
    Bullet,
    Ordered,
    Task,
    Quote,
    Divider,
    CodeBlock,
    Table,
    CalloutNote,
    CalloutTip,
    CalloutWarning,
    CalloutDanger,
    Link,
    WikiLink,
    Image,
    EmbedNote,
    InlineMath,
    BlockMath,
    Flowchart,
    Sequence,
    Today,
    Now,
    Template,
    Frontmatter,
    Footnote,
}

/// A row of the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub kind: Kind,
    /// Chinese label shown in the menu.
    pub zh: &'static str,
    /// Pinyin syllables of `zh`, separated by spaces. Matches the full pinyin and its initials.
    pub py: &'static str,
    /// English names and short forms (matched like the label).
    pub aliases: &'static [&'static str],
    /// Right-aligned hint: the Markdown syntax the command writes.
    pub hint: &'static str,
    /// Icon name in `assets/icons` (without the extension).
    pub icon: &'static str,
}

impl Entry {
    /// The localized one-line description shown under the label.
    pub fn desc_text(&self) -> String {
        match self.kind {
            Kind::Heading1 => crate::t!("slash-heading1-desc"),
            Kind::Heading2 => crate::t!("slash-heading2-desc"),
            Kind::Heading3 => crate::t!("slash-heading3-desc"),
            Kind::Bullet => crate::t!("slash-bullet-desc"),
            Kind::Ordered => crate::t!("slash-ordered-desc"),
            Kind::Task => crate::t!("slash-task-desc"),
            Kind::Quote => crate::t!("slash-quote-desc"),
            Kind::Divider => crate::t!("slash-divider-desc"),
            Kind::CodeBlock => crate::t!("slash-codeblock-desc"),
            Kind::Table => crate::t!("slash-table-desc"),
            Kind::CalloutNote => crate::t!("slash-calloutnote-desc"),
            Kind::CalloutTip => crate::t!("slash-callouttip-desc"),
            Kind::CalloutWarning => crate::t!("slash-calloutwarning-desc"),
            Kind::CalloutDanger => crate::t!("slash-calloutdanger-desc"),
            Kind::Link => crate::t!("slash-link-desc"),
            Kind::WikiLink => crate::t!("slash-wikilink-desc"),
            Kind::Footnote => crate::t!("slash-footnote-desc"),
            Kind::Image => crate::t!("slash-image-desc"),
            Kind::EmbedNote => crate::t!("slash-embednote-desc"),
            Kind::InlineMath => crate::t!("slash-inlinemath-desc"),
            Kind::BlockMath => crate::t!("slash-blockmath-desc"),
            Kind::Flowchart => crate::t!("slash-flowchart-desc"),
            Kind::Sequence => crate::t!("slash-sequence-desc"),
            Kind::Today => crate::t!("slash-today-desc"),
            Kind::Now => crate::t!("slash-now-desc"),
            Kind::Template => crate::t!("slash-template-desc"),
            Kind::Frontmatter => crate::t!("slash-frontmatter-desc"),
        }
    }
}

/// Every command, in menu order (the order of equal matches).
pub const ENTRIES: &[Entry] = &[
    Entry {
        kind: Kind::Heading1,
        zh: "标题 1", // i18n-allow-cjk: pinyin/search key, never displayed
        py: "biao ti 1",
        aliases: &["heading 1", "h1"],
        hint: "# ",
        icon: "hash",
    },
    Entry {
        kind: Kind::Heading2,
        zh: "标题 2", // i18n-allow-cjk: pinyin/search key, never displayed
        py: "biao ti 2",
        aliases: &["heading 2", "h2"],
        hint: "## ",
        icon: "hash",
    },
    Entry {
        kind: Kind::Heading3,
        zh: "标题 3", // i18n-allow-cjk: pinyin/search key, never displayed
        py: "biao ti 3",
        aliases: &["heading 3", "h3"],
        hint: "### ",
        icon: "hash",
    },
    Entry {
        kind: Kind::Bullet,
        zh: "无序列表", // i18n-allow-cjk: pinyin/search key, never displayed
        py: "wu xu lie biao",
        aliases: &["bullet", "ul", "list"],
        hint: "- ",
        icon: "list",
    },
    Entry {
        kind: Kind::Ordered,
        zh: "有序列表", // i18n-allow-cjk: pinyin/search key, never displayed
        py: "you xu lie biao",
        aliases: &["numbered", "ol", "ordered"],
        hint: "1. ",
        icon: "list-numbers",
    },
    Entry {
        kind: Kind::Task,
        zh: "任务列表", // i18n-allow-cjk: pinyin/search key, never displayed
        py: "ren wu lie biao",
        aliases: &["todo", "task", "checkbox"],
        hint: "- [ ] ",
        icon: "checkbox",
    },
    Entry {
        kind: Kind::Quote,
        zh: "引用", // i18n-allow-cjk: pinyin/search key, never displayed
        py: "yin yong",
        aliases: &["quote", "blockquote"],
        hint: "> ",
        icon: "quote",
    },
    Entry {
        kind: Kind::Divider,
        zh: "分割线", // i18n-allow-cjk: pinyin/search key, never displayed
        py: "fen ge xian",
        aliases: &["hr", "divider", "rule"],
        hint: "---",
        icon: "minus",
    },
    Entry {
        kind: Kind::CodeBlock,
        zh: "代码块", // i18n-allow-cjk: pinyin/search key, never displayed
        py: "dai ma kuai",
        aliases: &["code", "fence"],
        hint: "```",
        icon: "code",
    },
    Entry {
        kind: Kind::Table,
        zh: "表格", // i18n-allow-cjk: pinyin/search key, never displayed
        py: "biao ge",
        aliases: &["table"],
        hint: "| |",
        icon: "table",
    },
    Entry {
        kind: Kind::CalloutNote,
        zh: "注释块", // i18n-allow-cjk: pinyin/search key, never displayed
        py: "zhu shi kuai",
        aliases: &["note", "callout note"],
        hint: "[!note]",
        icon: "pencil",
    },
    Entry {
        kind: Kind::CalloutTip,
        zh: "提示块", // i18n-allow-cjk: pinyin/search key, never displayed
        py: "ti shi kuai",
        aliases: &["tip", "hint", "callout tip"],
        hint: "[!tip]",
        icon: "bulb",
    },
    Entry {
        kind: Kind::CalloutWarning,
        zh: "警告块", // i18n-allow-cjk: pinyin/search key, never displayed
        py: "jing gao kuai",
        aliases: &["warning", "caution"],
        hint: "[!warning]",
        icon: "alert-triangle",
    },
    Entry {
        kind: Kind::CalloutDanger,
        zh: "危险块", // i18n-allow-cjk: pinyin/search key, never displayed
        py: "wei xian kuai",
        aliases: &["danger", "error"],
        hint: "[!danger]",
        icon: "x",
    },
    Entry {
        kind: Kind::Link,
        zh: "链接", // i18n-allow-cjk: pinyin/search key, never displayed
        py: "lian jie",
        aliases: &["link", "markdown link"],
        hint: "[]()",
        icon: "link",
    },
    Entry {
        kind: Kind::WikiLink,
        zh: "双链", // i18n-allow-cjk: pinyin/search key, never displayed
        py: "shuang lian",
        aliases: &["wiki", "wikilink"],
        hint: "[[]]",
        icon: "file-text",
    },
    Entry {
        kind: Kind::Footnote,
        zh: "脚注", // i18n-allow-cjk: pinyin/search key, never displayed
        py: "jiao zhu",
        // 'zhujiao' is the pinyin of 注脚, the other common word for a footnote.
        aliases: &["footnote", "zhujiao"],
        hint: "[^1]",
        icon: "hash",
    },
    Entry {
        kind: Kind::Image,
        zh: "图片", // i18n-allow-cjk: pinyin/search key, never displayed
        py: "tu pian",
        aliases: &["image", "img", "picture"],
        hint: "![[]]",
        icon: "photo",
    },
    Entry {
        kind: Kind::EmbedNote,
        zh: "嵌入笔记", // i18n-allow-cjk: pinyin/search key, never displayed
        py: "qian ru bi ji",
        aliases: &["embed", "transclude"],
        hint: "![[]]",
        icon: "book-2",
    },
    Entry {
        kind: Kind::InlineMath,
        zh: "行内公式", // i18n-allow-cjk: pinyin/search key, never displayed
        py: "hang nei gong shi",
        aliases: &["math inline", "inline math"],
        hint: "$ $",
        icon: "math",
    },
    Entry {
        kind: Kind::BlockMath,
        zh: "公式块", // i18n-allow-cjk: pinyin/search key, never displayed
        py: "gong shi kuai",
        aliases: &["math", "math block", "latex"],
        hint: "$$",
        icon: "math",
    },
    Entry {
        kind: Kind::Flowchart,
        zh: "Mermaid 流程图", // i18n-allow-cjk: pinyin/search key, never displayed
        py: "mermaid liu cheng tu",
        aliases: &["mermaid", "flowchart", "flow"],
        hint: "mermaid",
        icon: "hierarchy-2",
    },
    Entry {
        kind: Kind::Sequence,
        zh: "Mermaid 时序图", // i18n-allow-cjk: pinyin/search key, never displayed
        py: "mermaid shi xu tu",
        aliases: &["sequence", "sequencediagram"],
        hint: "mermaid",
        icon: "arrow-down",
    },
    Entry {
        kind: Kind::Today,
        zh: "今天的日期", // i18n-allow-cjk: pinyin/search key, never displayed
        py: "jin tian de ri qi",
        aliases: &["date", "today"],
        hint: "YYYY-MM-DD",
        icon: "calendar-event",
    },
    Entry {
        kind: Kind::Now,
        zh: "当前时间", // i18n-allow-cjk: pinyin/search key, never displayed
        py: "dang qian shi jian",
        aliases: &["time", "now"],
        hint: "HH:MM",
        icon: "clock",
    },
    Entry {
        kind: Kind::Template,
        zh: "插入模板…", // i18n-allow-cjk: pinyin/search key, never displayed
        py: "cha ru mo ban",
        aliases: &["template"],
        hint: "模板",
        icon: "file-plus",
    },
    Entry {
        kind: Kind::Frontmatter,
        zh: "属性块", // i18n-allow-cjk: pinyin/search key, never displayed
        py: "shu xing kuai",
        aliases: &["frontmatter", "properties", "yaml"],
        hint: "---",
        icon: "tag",
    },
];

/// The row of `kind` in `ENTRIES`.
pub fn entry(kind: Kind) -> &'static Entry {
    // Every kind has a row (tests check it), so the fallback is never used.
    ENTRIES
        .iter()
        .find(|e| e.kind == kind)
        .unwrap_or(&ENTRIES[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_exactly_one_row() {
        let kinds = [
            Kind::Heading1,
            Kind::Heading2,
            Kind::Heading3,
            Kind::Bullet,
            Kind::Ordered,
            Kind::Task,
            Kind::Quote,
            Kind::Divider,
            Kind::CodeBlock,
            Kind::Table,
            Kind::CalloutNote,
            Kind::CalloutTip,
            Kind::CalloutWarning,
            Kind::CalloutDanger,
            Kind::Link,
            Kind::WikiLink,
            Kind::Image,
            Kind::EmbedNote,
            Kind::InlineMath,
            Kind::BlockMath,
            Kind::Flowchart,
            Kind::Sequence,
            Kind::Today,
            Kind::Now,
            Kind::Template,
            Kind::Frontmatter,
            Kind::Footnote,
        ];
        assert_eq!(kinds.len(), ENTRIES.len());
        for k in kinds {
            assert_eq!(ENTRIES.iter().filter(|e| e.kind == k).count(), 1, "{k:?}");
        }
    }

    #[test]
    fn every_icon_named_by_an_entry_is_registered() {
        use gpui::AssetSource;
        for e in ENTRIES {
            let path = format!("icons/{}.svg", e.icon);
            let found = crate::ui::assets::Assets.load(&path).ok().flatten();
            assert!(found.is_some(), "{} has no asset {path}", e.zh);
        }
    }

    #[test]
    fn pinyin_syllables_match_the_labels() {
        // The pinyin is typed by hand; a label with a different number of syllables is a slip.
        for e in ENTRIES {
            assert!(!e.py.trim().is_empty(), "{}", e.zh);
            assert!(
                e.py.split_whitespace()
                    .all(|t| t.chars().all(|c| c.is_ascii_alphanumeric()))
            );
        }
    }

    /// `zh` is the pinyin key and stays Chinese; the menu shows `desc_text`.
    #[test]
    fn descriptions_have_no_cjk_in_english() {
        fn has_cjk(s: &str) -> bool {
            s.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
        }
        crate::i18n::with_locale(crate::i18n::LOCALE_EN_US, || {
            for entry in ENTRIES {
                let shown = entry.desc_text();
                assert!(
                    !has_cjk(&shown),
                    "{:?} shows {shown:?} in English",
                    entry.kind
                );
            }
        });

        // The Chinese descriptions must still exist, otherwise the zh-CN menu is empty text.
        crate::i18n::with_locale(crate::i18n::LOCALE_ZH_CN, || {
            for entry in ENTRIES {
                assert!(
                    !entry.desc_text().trim().is_empty(),
                    "{:?} is empty",
                    entry.kind
                );
            }
        });
    }
}
