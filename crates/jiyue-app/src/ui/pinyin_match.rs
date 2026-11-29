//! Chinese pinyin & initial fuzzy matching shared by Quick Switcher (`Ctrl+K`),
//! Command Palette (`Ctrl+P`), and inline `[[` / `![[` / `#` completions.

use pinyin::ToPinyin;

/// Returns a match score (`0` = no match; higher = stronger match).
/// `query_lower` must already be trimmed and lowercased.
pub fn match_score(text: &str, query_lower: &str) -> u32 {
    if query_lower.is_empty() {
        return 1;
    }
    let text_lower = text.to_lowercase();
    if text_lower == query_lower {
        return 100;
    }
    if text_lower.starts_with(query_lower) {
        return 85;
    }
    if text_lower.contains(query_lower) {
        return 70;
    }

    let has_ascii_alpha = query_lower.bytes().any(|b| b.is_ascii_alphabetic());
    let has_cjk = text_lower.chars().any(|c| c.to_pinyin().is_some());
    if has_ascii_alpha && has_cjk {
        let mut initials = String::new();
        let mut initials_compact = String::new();
        let mut full = String::new();
        let mut tokens: Vec<String> = Vec::new();
        for ch in text_lower.chars() {
            if let Some(py) = ch.to_pinyin() {
                let plain = py.plain();
                if let Some(first) = plain.chars().next() {
                    initials.push(first);
                    initials_compact.push(first);
                }
                full.push_str(plain);
                tokens.push(plain.to_owned());
            } else {
                initials.push(ch);
                if !ch.is_whitespace() {
                    initials_compact.push(ch);
                    tokens.push(ch.to_string());
                }
                full.push(ch);
            }
        }

        if initials == query_lower || initials_compact == query_lower {
            return 65;
        }
        if initials.starts_with(query_lower) || initials_compact.starts_with(query_lower) {
            return 60;
        }
        if full.starts_with(query_lower) {
            return 58;
        }
        if initials.contains(query_lower) || initials_compact.contains(query_lower) {
            return 52;
        }
        if full.contains(query_lower) {
            return 48;
        }
        if matches_syllable_chain(&tokens, query_lower) {
            return 45;
        }
    }

    if is_subsequence(query_lower, &text_lower) {
        return 25;
    }
    0
}

/// True when `text` matches `query_lower` (`query_lower` already trimmed and lowercased).
pub fn matches(text: &str, query_lower: &str) -> bool {
    match_score(text, query_lower) > 0
}

fn is_subsequence(q: &str, hay: &str) -> bool {
    let mut it = hay.chars();
    q.chars().all(|c| it.any(|k| k == c))
}

/// Matches a query against a sequence of syllables / characters where each token may consume
/// either its initial character, any non-empty prefix of its pinyin, or its full string.
fn matches_syllable_chain(tokens: &[String], query: &str) -> bool {
    let q_no_ws: String = query.chars().filter(|c| !c.is_whitespace()).collect();
    if q_no_ws.is_empty() || tokens.is_empty() {
        return false;
    }
    for start in 0..tokens.len() {
        if dp_match(&tokens[start..], &q_no_ws) {
            return true;
        }
    }
    false
}

fn dp_match(tokens: &[String], q: &str) -> bool {
    if q.is_empty() {
        return true;
    }
    let Some((first, rest_tokens)) = tokens.split_first() else {
        return false;
    };
    // Try consuming a prefix of `first` (at least 1 char, up to first.len()).
    for (idx, _) in first.char_indices() {
        let end = idx + first[idx..].chars().next().map_or(0, char::len_utf8);
        let prefix = &first[..end];
        if let Some(tail) = q.strip_prefix(prefix)
            && dp_match(rest_tokens, tail)
        {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_prefix_substring_and_pinyin_ordering() {
        assert_eq!(match_score("日记", "日记"), 100);
        assert!(match_score("日记本", "日记") > match_score("我的日记", "日记"));
        assert!(match_score("我的日记", "日记") > match_score("日记", "rj"));
        assert!(match_score("日记", "rj") >= 60);
        assert!(match_score("日记", "riji") >= 48);
        assert!(match_score("架构观", "jgg") >= 60);
        assert!(match_score("立即同步", "tb") >= 48);
        assert!(match_score("立即同步", "tongbu") >= 48);
    }

    #[test]
    fn mixed_cjk_ascii_and_syllable_prefix_match() {
        assert!(matches("Rust 笔记", "rustbj"));
        assert!(matches("Rust 笔记", "rustbiji"));
        assert!(!matches("Rust 笔记", "rj"));
        assert!(matches("架构设计", "jiagsj"));
        assert!(!matches("架构设计", "xyz"));
    }
}
