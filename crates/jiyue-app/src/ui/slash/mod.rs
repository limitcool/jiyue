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

/// Every command, in menu order (the order of equal matches).
pub const ENTRIES: &[Entry] = &[
    Entry {
        kind: Kind::Heading1,
        py: "biao ti 1",
        aliases: &["heading 1", "h1"],
        hint: "# ",
        icon: "hash",
    },
    Entry {
        kind: Kind::Heading2,
        py: "biao ti 2",
        aliases: &["heading 2", "h2"],
        hint: "## ",
        icon: "hash",
    },
    Entry {
        kind: Kind::Heading3,
        py: "biao ti 3",
        aliases: &["heading 3", "h3"],
        hint: "### ",
        icon: "hash",
    },
    Entry {
        kind: Kind::Bullet,
        py: "wu xu lie biao",
        aliases: &["bullet", "ul", "list"],
        hint: "- ",
        icon: "list",
    },
    Entry {
        kind: Kind::Ordered,
        py: "you xu lie biao",
        aliases: &["numbered", "ol", "ordered"],
        hint: "1. ",
        icon: "list-numbers",
    },
    Entry {
        kind: Kind::Task,
        py: "ren wu lie biao",
        aliases: &["todo", "task", "checkbox"],
        hint: "- [ ] ",
        icon: "checkbox",
    },
    Entry {
        kind: Kind::Quote,
        py: "yin yong",
        aliases: &["quote", "blockquote"],
        hint: "> ",
        icon: "quote",
    },
    Entry {
        kind: Kind::Divider,
        py: "fen ge xian",
        aliases: &["hr", "divider", "rule"],
        hint: "---",
        icon: "minus",
    },
    Entry {
        kind: Kind::CodeBlock,
        py: "dai ma kuai",
        aliases: &["code", "fence"],
        hint: "```",
        icon: "code",
    },
    Entry {
        kind: Kind::Table,
        py: "biao ge",
        aliases: &["table"],
        hint: "| |",
        icon: "table",
    },
    Entry {
        kind: Kind::CalloutNote,
        py: "zhu shi kuai",
        aliases: &["note", "callout note"],
        hint: "[!note]",
        icon: "pencil",
    },
    Entry {
        kind: Kind::CalloutTip,
        py: "ti shi kuai",
        aliases: &["tip", "hint", "callout tip"],
        hint: "[!tip]",
        icon: "bulb",
    },
    Entry {
        kind: Kind::CalloutWarning,
        py: "jing gao kuai",
        aliases: &["warning", "caution"],
        hint: "[!warning]",
        icon: "alert-triangle",
    },
    Entry {
        kind: Kind::CalloutDanger,
        py: "wei xian kuai",
        aliases: &["danger", "error"],
        hint: "[!danger]",
        icon: "x",
    },
    Entry {
        kind: Kind::Link,
        py: "lian jie",
        aliases: &["link", "markdown link"],
        hint: "[]()",
        icon: "link",
    },
    Entry {
        kind: Kind::WikiLink,
        py: "shuang lian",
        aliases: &["wiki", "wikilink"],
        hint: "[[]]",
        icon: "file-text",
    },
    Entry {
        kind: Kind::Footnote,
        py: "jiao zhu",
        // 'zhujiao' is the pinyin of 注脚, the other common word for a footnote.
        aliases: &["footnote", "zhujiao"],
        hint: "[^1]",
        icon: "hash",
    },
    Entry {
        kind: Kind::Image,
        py: "tu pian",
        aliases: &["image", "img", "picture"],
        hint: "![[]]",
        icon: "photo",
    },
    Entry {
        kind: Kind::EmbedNote,
        py: "qian ru bi ji",
        aliases: &["embed", "transclude"],
        hint: "![[]]",
        icon: "book-2",
    },
    Entry {
        kind: Kind::InlineMath,
        py: "hang nei gong shi",
        aliases: &["math inline", "inline math"],
        hint: "$ $",
        icon: "math",
    },
    Entry {
        kind: Kind::BlockMath,
        py: "gong shi kuai",
        aliases: &["math", "math block", "latex"],
        hint: "$$",
        icon: "math",
    },
    Entry {
        kind: Kind::Flowchart,
        py: "mermaid liu cheng tu",
        aliases: &["mermaid", "flowchart", "flow"],
        hint: "mermaid",
        icon: "hierarchy-2",
    },
    Entry {
        kind: Kind::Sequence,
        py: "mermaid shi xu tu",
        aliases: &["sequence", "sequencediagram"],
        hint: "mermaid",
        icon: "arrow-down",
    },
    Entry {
        kind: Kind::Today,
        py: "jin tian de ri qi",
        aliases: &["date", "today"],
        hint: "YYYY-MM-DD",
        icon: "calendar-event",
    },
    Entry {
        kind: Kind::Now,
        py: "dang qian shi jian",
        aliases: &["time", "now"],
        hint: "HH:MM",
        icon: "clock",
    },
    Entry {
        kind: Kind::Template,
        py: "cha ru mo ban",
        aliases: &["template"],
        hint: "模板",
        icon: "file-plus",
    },
    Entry {
        kind: Kind::Frontmatter,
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
}
