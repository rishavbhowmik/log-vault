//! `[[page]]` references inside block content.

use std::collections::BTreeSet;
use std::ops::Range;

/// One `[[name]]` occurrence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefSpan {
    /// Byte range of the whole `[[name]]`.
    pub range: Range<usize>,
    /// The trimmed page name.
    pub name: String,
}

/// Finds every reference in `content`, skipping inline code and fenced code.
#[must_use]
pub fn ref_spans(content: &str) -> Vec<RefSpan> {
    let mut spans = Vec::new();
    let mut in_fence = false;
    let mut offset = 0;
    for line in content.split('\n') {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
        } else if !in_fence {
            scan_line(line, offset, &mut spans);
        }
        offset += line.len() + 1;
    }
    spans
}

fn scan_line(line: &str, offset: usize, spans: &mut Vec<RefSpan>) {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'`' {
            // Skip a closed inline code span. A lone backtick is plain text.
            if let Some(close) = line[i + 1..].find('`') {
                i += close + 2;
                continue;
            }
        } else if bytes[i] == b'[' && bytes.get(i + 1) == Some(&b'[') {
            if let Some(len) = line[i + 2..].find("]]") {
                let inner = &line[i + 2..i + 2 + len];
                let name = inner.trim();
                if !name.is_empty() && !inner.contains(['[', ']']) {
                    let end = i + len + 4;
                    spans.push(RefSpan {
                        range: offset + i..offset + end,
                        name: name.to_string(),
                    });
                    i = end;
                    continue;
                }
            }
        }
        i += 1;
    }
}

/// The set of page names `content` references.
#[must_use]
pub fn extract_refs(content: &str) -> BTreeSet<String> {
    ref_spans(content).into_iter().map(|s| s.name).collect()
}

/// Replaces every reference to `old` with `[[new]]`. `None` if nothing changed.
#[must_use]
pub fn rewrite_refs(content: &str, old: &str, new: &str) -> Option<String> {
    map_refs(content, |name| (name == old).then(|| new.to_string()))
}

/// Replaces each reference for which `rename` gives a new name with
/// `[[that name]]`. `None` if nothing changed.
pub fn map_refs(content: &str, mut rename: impl FnMut(&str) -> Option<String>) -> Option<String> {
    let mut out = String::new();
    let mut last = 0;
    for span in ref_spans(content) {
        if let Some(new) = rename(&span.name) {
            out.push_str(&content[last..span.range.start]);
            out.push_str("[[");
            out.push_str(&new);
            out.push_str("]]");
            last = span.range.end;
        }
    }
    if last == 0 {
        return None;
    }
    out.push_str(&content[last..]);
    Some(out)
}

/// A usable page name: non-empty, trimmed, without `[`, `]` or line breaks.
#[must_use]
pub fn is_valid_name(name: &str) -> bool {
    !name.is_empty() && name == name.trim() && !name.contains(['[', ']', '\n', '\r'])
}

/// Journal pages are named by a real date, `YYYY-MM-DD`.
#[must_use]
pub fn is_journal_name(name: &str) -> bool {
    name.len() == 10 && chrono::NaiveDate::parse_from_str(name, "%Y-%m-%d").is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn names(content: &str) -> Vec<String> {
        ref_spans(content).into_iter().map(|s| s.name).collect()
    }

    #[test]
    fn finds_references() {
        assert_eq!(names("met [[Alice]] and [[ Bob ]]"), ["Alice", "Bob"]);
        assert_eq!(names("[[a [[b]] c"), ["b"]);
        assert_eq!(names("[[]] [[ ]] [[a]b]] [[x"), [] as [&str; 0]);
        assert_eq!(names("día [[Señor Ñ]]"), ["Señor Ñ"]);
    }

    #[test]
    fn ignores_code() {
        assert_eq!(names("`[[code]]` then [[real]]"), ["real"]);
        assert_eq!(names("lone ` tick [[real]]"), ["real"]);
        assert_eq!(names("before\n```\n[[fenced]]\n```\n[[after]]"), ["after"]);
    }

    #[test]
    fn rewrites_only_exact_matches() {
        assert_eq!(
            rewrite_refs("[[Rust]] [[rust]] `[[Rust]]` [[ Rust ]]", "Rust", "Go").as_deref(),
            Some("[[Go]] [[rust]] `[[Rust]]` [[Go]]")
        );
        assert_eq!(rewrite_refs("no refs", "Rust", "Go"), None);
    }

    #[test]
    fn names_and_journals() {
        assert!(is_valid_name("Rust book"));
        assert!(!is_valid_name(" padded") && !is_valid_name("") && !is_valid_name("a]b"));
        assert!(is_journal_name("2026-12-06"));
        assert!(!is_journal_name("2026-13-06") && !is_journal_name("2026-1-6"));
    }

    proptest! {
        /// Rename must retarget exactly the references to `old`, nothing else.
        #[test]
        fn rewrite_agrees_with_extract(content in "(\\[\\[[ab ]{0,3}\\]\\]|`|\\[|\\]|x|\n|```){0,12}") {
            let before = extract_refs(&content);
            let after = extract_refs(&rewrite_refs(&content, "a", "z").unwrap_or(content.clone()));
            let expected: BTreeSet<String> =
                before.iter().map(|n| if n == "a" { "z".to_string() } else { n.clone() }).collect();
            prop_assert_eq!(after, expected);
        }
    }
}
