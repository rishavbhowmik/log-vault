//! References (links) inside block content: `[[page]]`, `#tag` and
//! `#[[Multi word]]`. Also the page-name and journal-name rules.

use std::collections::BTreeSet;
use std::ops::Range;

/// One link: `[[name]]`, `#name` or `#[[name]]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefSpan {
    /// Byte range of the whole link, with its `[[ ]]` or `#`.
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
        } else if bytes[i] == b'#' && starts_tag(line, i) {
            if let Some((len, name)) = tag_name(&line[i + 1..]) {
                spans.push(RefSpan {
                    range: offset + i..offset + i + 1 + len,
                    name,
                });
                i += 1 + len;
                continue;
            }
        }
        i += 1;
    }
}

/// A `#` at position `i` starts a tag if it is at the start of the line or
/// after whitespace. So `a#b` is plain text, and so is `#` inside a URL.
fn starts_tag(line: &str, i: usize) -> bool {
    line[..i]
        .chars()
        .next_back()
        .is_none_or(char::is_whitespace)
}

/// The name of a tag that starts right after a `#`, and how many bytes of
/// the input it uses. `None` if what follows is not a tag:
/// - `#name`: ends at whitespace or end of line. Trailing punctuation that
///   ends a sentence is left outside the tag (so `#tag,` is the tag "tag").
/// - `#[[Multi word]]`: the `[[ ]]` form, with a space-separated name.
/// - Nothing (empty or whitespace after the `#`): not a tag.
fn tag_name(after: &str) -> Option<(usize, String)> {
    if let Some(rest) = after.strip_prefix("[[") {
        let close = rest.find("]]")?;
        let name = rest[..close].trim();
        if name.is_empty() || name.contains(['[', ']']) {
            return None;
        }
        return Some((2 + close + 2, name.to_string()));
    }
    let end = after
        .find(|c: char| c.is_whitespace())
        .unwrap_or(after.len());
    let trimmed = after[..end].trim_end_matches(|c: char| ",.;:!?)]}".contains(c));
    // A page name can't hold brackets, so `#[link](url)` is not a tag.
    if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.contains(['[', ']']) {
        return None;
    }
    Some((trimmed.len(), trimmed.to_string()))
}

/// The set of page names `content` references.
#[must_use]
pub fn extract_refs(content: &str) -> BTreeSet<String> {
    ref_spans(content).into_iter().map(|s| s.name).collect()
}

/// Replaces every reference to `old` with one to `new`, in the form it was
/// written in (see `map_refs`). `None` if nothing changed.
#[must_use]
pub fn rewrite_refs(content: &str, old: &str, new: &str) -> Option<String> {
    map_refs(content, |name| (name == old).then(|| new.to_string()))
}

/// Replaces each reference for which `rename` gives a new name. The link
/// is written again in the form it had: `[[new]]` stays `[[ ]]`, `#new`
/// stays a tag (`#[[Multi word]]` for a name with spaces), and the right
/// amount of the original text is replaced so spacing around it is kept.
/// `None` if nothing changed.
pub fn map_refs(content: &str, mut rename: impl FnMut(&str) -> Option<String>) -> Option<String> {
    let mut out = String::new();
    let mut last = 0;
    for span in ref_spans(content) {
        let Some(new) = rename(&span.name) else {
            continue;
        };
        let original = &content[span.range.clone()];
        let replacement = write_link(original, &new);
        out.push_str(&content[last..span.range.start]);
        out.push_str(&replacement);
        last = span.range.end;
    }
    if last == 0 {
        return None;
    }
    out.push_str(&content[last..]);
    Some(out)
}

/// Writes `name` as a link in the same form as `original`: `[[name]]`,
/// `#[[name]]` or `#name`. A plain tag is kept plain only if `#name` reads
/// back as the same name; otherwise (spaces, or punctuation at its end) it
/// becomes `#[[name]]`. A `#[[ ]]` tag stays as it is: text may follow it
/// directly, which a plain tag would swallow.
fn write_link(original: &str, name: &str) -> String {
    let plain =
        !original.starts_with("#[[") && tag_name(name) == Some((name.len(), name.to_string()));
    if original.starts_with("[[") {
        format!("[[{name}]]")
    } else if plain {
        format!("#{name}")
    } else {
        format!("#[[{name}]]")
    }
}

/// `name` written as a tag: `#name`, or `#[[name]]` if a plain tag would not
/// read back as that name (spaces, or punctuation at its end).
#[must_use]
pub fn tag_text(name: &str) -> String {
    write_link("#", name)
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
    fn tags_are_links_too() {
        // `#name`, `#[[Multi word]]`, trailing punctuation is left alone.
        assert_eq!(
            names("saw #Alice and #[[Alicia Smith]], then #rust."),
            ["Alice", "Alicia Smith", "rust"]
        );
        // Needs a boundary before it; empty tag; code; a tag can end a line.
        assert_eq!(
            names("not a tag#here, # no, nor ## nor #, done"),
            [] as [&str; 0]
        );
        assert_eq!(names("`#code` and #real"), ["real"]);
        assert_eq!(
            names("#[a link](http://x.org) #a[b #[[open"),
            [] as [&str; 0]
        );
        assert_eq!(names("`http://x.org/#top` and a real #tag"), ["tag"]);
        assert_eq!(names("line1 #a\nline2 #b"), ["a", "b"]);
    }

    #[test]
    fn rename_keeps_the_form_of_each_link() {
        // `[[ ]]` stays `[[ ]]`; `#x` stays `#x`; a multi-word new name takes `#[[ ]]`.
        assert_eq!(
            rewrite_refs("hi [[Alice]] and #Alice", "Alice", "Alicia").as_deref(),
            Some("hi [[Alicia]] and #Alicia")
        );
        assert_eq!(
            rewrite_refs("#Alice", "Alice", "Alicia Smith").as_deref(),
            Some("#[[Alicia Smith]]")
        );
        // A name that `#name` would not read back as itself.
        assert_eq!(
            rewrite_refs("#Alice", "Alice", "Alice Jr.").as_deref(),
            Some("#[[Alice Jr.]]")
        );
        assert_eq!(
            rewrite_refs("#Alice", "Alice", "A.").as_deref(),
            Some("#[[A.]]")
        );
        // Text right after a `#[[ ]]` tag must not become part of the tag.
        assert_eq!(
            rewrite_refs("#[[Alice]]s", "Alice", "Bob").as_deref(),
            Some("#[[Bob]]s")
        );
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
        fn rewrite_agrees_with_extract(content in "(\\[\\[[ab ]{0,3}\\]\\]|#a|#|,| |`|\\[|\\]|x|\n|```){0,12}") {
            let before = extract_refs(&content);
            let after = extract_refs(&rewrite_refs(&content, "a", "z").unwrap_or(content.clone()));
            let expected: BTreeSet<String> =
                before.iter().map(|n| if n == "a" { "z".to_string() } else { n.clone() }).collect();
            prop_assert_eq!(after, expected);
        }
    }
}
