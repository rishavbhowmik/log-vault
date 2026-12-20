//! References (links) inside block content: `[[page]]`, `#tag` and
//! `#[[Multi word]]`. Also the page-name and journal-name rules.

use chrono::NaiveDate;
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

/// How a link is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkForm {
    /// `[[name]]`
    Brackets,
    /// `#[[name]]`
    TagBrackets,
    /// `#name`
    Tag,
}

/// A link that is being typed, up to the cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedLink {
    /// Where the link starts in the text: its `[[` or `#`.
    pub start: usize,
    pub form: LinkForm,
    /// The name so far.
    pub name: String,
}

/// Finds every reference in `content`, skipping inline code and fenced code.
#[must_use]
pub fn ref_spans(content: &str) -> Vec<RefSpan> {
    let mut spans = Vec::new();
    for (start, line) in text_lines(content) {
        scan_line(line, line.len(), start, &mut spans);
    }
    spans
}

/// The link the cursor is in the middle of typing, if any. `at` is the
/// cursor's position in `text`. Read by the same rules as `ref_spans`:
/// nothing is being typed inside code, or after a tag has ended.
#[must_use]
pub fn typed_link(text: &str, at: usize) -> Option<TypedLink> {
    let (start, line) =
        text_lines(text).find(|(start, line)| (*start..=start + line.len()).contains(&at))?;
    scan_line(line, at - start, start, &mut Vec::new())
}

/// Each line that is not fenced code, with where it starts in `content`.
fn text_lines(content: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut in_fence = false;
    let mut offset = 0;
    content.split('\n').filter_map(move |line| {
        let start = offset;
        offset += line.len() + 1;
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
            return None;
        }
        (!in_fence).then_some((start, line))
    })
}

/// Reads `line` up to `end`: adds the links it finds to `spans`, and gives
/// the link still being typed at `end`, if any. `offset` is where the line
/// starts in the whole text.
fn scan_line(line: &str, end: usize, offset: usize, spans: &mut Vec<RefSpan>) -> Option<TypedLink> {
    let head = &line[..end];
    let bytes = head.as_bytes();
    // An unclosed `[[`: where it is, and whether a `#` makes it a tag.
    let mut open: Option<(usize, bool)> = None;
    // A `#name` that runs up to `end`.
    let mut typed_tag: Option<(usize, String)> = None;
    // Where the last tag stopped. A `#` right there starts the next tag.
    let mut tag_end = None;
    let mut i = 0;
    while i < bytes.len() {
        let starts_tag = |at: usize| tag_end == Some(at) || after_space(head, at);
        if bytes[i] == b'`' {
            // Skip a closed inline code span. A lone backtick is plain text.
            if let Some(close) = line[i + 1..].find('`') {
                if i + 1 + close >= end {
                    return None;
                }
                i += close + 2;
                continue;
            }
        } else if bytes[i..].starts_with(b"[[") {
            if let Some((len, name)) = bracket_name(&head[i..]) {
                spans.push(RefSpan {
                    range: offset + i..offset + i + len,
                    name,
                });
                i += len;
                continue;
            }
            // Not closed before `end`: it is being typed. A later one wins,
            // so the innermost `[[` is the link.
            if !head[i + 2..].contains("]]") {
                let tag = i > 0 && bytes[i - 1] == b'#' && starts_tag(i - 1);
                open = Some((i, tag));
            }
        } else if bytes[i] == b'#' && starts_tag(i) {
            if let Some((len, name)) = tag_name(&head[i + 1..]) {
                let stop = i + 1 + len;
                if stop == end && !bytes[i + 1..].starts_with(b"[[") {
                    typed_tag = Some((i, name.clone()));
                }
                spans.push(RefSpan {
                    range: offset + i..offset + stop,
                    name,
                });
                let after = &head[stop..];
                tag_end = Some(end - after.trim_start_matches(TAG_TAIL).len());
                i = stop;
                continue;
            }
            if i + 1 == end {
                typed_tag = Some((i, String::new()));
            }
        }
        i += 1;
    }
    if let Some((at, tag)) = open {
        return Some(TypedLink {
            start: offset + at - usize::from(tag),
            form: if tag {
                LinkForm::TagBrackets
            } else {
                LinkForm::Brackets
            },
            name: head[at + 2..].to_string(),
        });
    }
    typed_tag.map(|(at, name)| TypedLink {
        start: offset + at,
        form: LinkForm::Tag,
        name,
    })
}

/// Whether position `i` is at the start of the line or after whitespace.
/// A `#` there starts a tag. So `a#b` is plain text, and so is `#` inside a URL.
fn after_space(line: &str, i: usize) -> bool {
    line[..i]
        .chars()
        .next_back()
        .is_none_or(char::is_whitespace)
}

/// Punctuation that ends a sentence. At the end of a `#name` tag it is not
/// part of the name.
const TAG_TAIL: [char; 9] = [',', '.', ';', ':', '!', '?', ')', ']', '}'];

/// The link at the start of `text`, which starts with `[[`: how many bytes
/// it uses, and its name. The link ends at the first `]]`. Spaces around the
/// name are dropped. `None` if that is not a valid page name.
fn bracket_name(text: &str) -> Option<(usize, String)> {
    let close = text[2..].find("]]")?;
    let name = text[2..2 + close].trim();
    is_valid_name(name).then(|| (close + 4, name.to_string()))
}

/// The name of a tag that starts right after a `#`, and how many bytes of
/// the input it uses. `None` if what follows is not a tag:
/// - `#name`: ends at whitespace, at the next `#`, or at the end of the line.
///   Punctuation that ends a sentence is left outside (`#tag,` is "tag").
/// - `#[[Multi word]]`: the `[[ ]]` form.
/// - Nothing after the `#`: not a tag.
fn tag_name(after: &str) -> Option<(usize, String)> {
    if after.starts_with("[[") {
        return bracket_name(after);
    }
    let end = after
        .find(|c: char| c.is_whitespace() || c == '#')
        .unwrap_or(after.len());
    let name = after[..end].trim_end_matches(TAG_TAIL);
    // `#[link](url)` is not a tag, so a plain tag holds no brackets.
    (!name.is_empty() && !name.contains(['[', ']'])).then(|| (name.len(), name.to_string()))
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

/// A usable page name: not empty, no spaces at its ends, no line break, no
/// `[[` or `]]`, not starting with `[`, not ending with `]`. Every such name
/// reads back as itself from `[[name]]`.
#[must_use]
pub fn is_valid_name(name: &str) -> bool {
    !name.is_empty()
        && name == name.trim()
        && !name.contains(['\n', '\r'])
        && !name.contains("[[")
        && !name.contains("]]")
        && !name.starts_with('[')
        && !name.ends_with(']')
}

/// The day a journal page is for. Journal pages are named by a real date,
/// written `YYYY-MM-DD` and no other way.
#[must_use]
pub fn journal_date(name: &str) -> Option<NaiveDate> {
    let date = NaiveDate::parse_from_str(name, "%Y-%m-%d").ok()?;
    (date.format("%Y-%m-%d").to_string() == name).then_some(date)
}

/// Whether `name` is a journal page's name.
#[must_use]
pub fn is_journal_name(name: &str) -> bool {
    journal_date(name).is_some()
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
        assert_eq!(names("[[]] [[ ]] [[x"), [] as [&str; 0]);
        assert_eq!(names("día [[Señor Ñ]]"), ["Señor Ñ"]);
        // Spaces at the ends are not part of the name. A dot is.
        assert_eq!(names("[[ abc]] [[a.]]"), ["abc", "a."]);
    }

    #[test]
    fn a_name_may_hold_single_brackets() {
        assert_eq!(
            names("[[a]b]] [[todo [x] list]] [[C [beta]]"),
            ["a]b", "todo [x] list", "C [beta"]
        );
        // Brackets around a link are not part of its name.
        assert_eq!(names("[see [[Rust]]] and [[[Go]]"), ["Rust", "Go"]);
        assert_eq!(names("[[ [abc]] [[abc] ]]"), [] as [&str; 0]);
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
        // A tag ends at the next `#`, which starts another tag.
        assert_eq!(
            names("#a#b #c.#d #[[e f]]#g #v1.2"),
            ["a", "b", "c", "d", "e f", "g", "v1.2"]
        );
    }

    #[test]
    fn the_link_being_typed_is_found() {
        let typed = |text: &str| typed_link(text, text.len()).map(|t| (t.start, t.form, t.name));
        assert_eq!(
            typed("call [[Ali"),
            Some((5, LinkForm::Brackets, "Ali".into()))
        );
        assert_eq!(typed("[["), Some((0, LinkForm::Brackets, String::new())));
        assert_eq!(typed("[[a]b"), Some((0, LinkForm::Brackets, "a]b".into())));
        assert_eq!(
            typed("a #[[Big ca"),
            Some((2, LinkForm::TagBrackets, "Big ca".into()))
        );
        assert_eq!(
            typed("line\nsee #to"),
            Some((9, LinkForm::Tag, "to".into()))
        );
        assert_eq!(typed("#"), Some((0, LinkForm::Tag, String::new())));
        assert_eq!(typed("#a#b"), Some((2, LinkForm::Tag, "b".into())));
        // A lone backtick is not code, so links are typed after it as usual.
        assert_eq!(typed("5` [[co"), Some((3, LinkForm::Brackets, "co".into())));
        // Closed links, headings, `a#b`, a tag that has ended, and code.
        for text in [
            "[[Alice]]",
            "[[Alice]] and",
            "# Heading",
            "a#b",
            "#tag done",
            "#tag.",
            "```\n[[co",
            "```\n#co",
        ] {
            assert_eq!(typed(text), None, "{text}");
        }
        // Inside inline code that is closed after the cursor.
        assert_eq!(typed_link("`[[co`", 5), None);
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
        assert!(is_valid_name("a]b") && is_valid_name("todo [x] list"));
        for bad in ["", " padded", "a[[b", "a]]b", "[a", "a]", "two\nlines"] {
            assert!(!is_valid_name(bad), "{bad}");
        }
        assert!(is_journal_name("2026-12-06"));
        for loose in ["2026-13-06", "2026-1-6", "2026- 1-06", "+2026-1-06"] {
            assert_eq!(journal_date(loose), None, "{loose}");
        }
    }

    proptest! {
        /// Rename must retarget exactly the references to `old`, nothing else.
        #[test]
        fn rewrite_agrees_with_extract(content in "(\\[\\[[ab\\] ]{0,3}\\]\\]|#a|#|,|\\.| |`|\\[|\\]|x|\n|```){0,12}") {
            let before = extract_refs(&content);
            let after = extract_refs(&rewrite_refs(&content, "a", "z").unwrap_or(content.clone()));
            let expected: BTreeSet<String> =
                before.iter().map(|n| if n == "a" { "z".to_string() } else { n.clone() }).collect();
            prop_assert_eq!(after, expected);
        }

        /// Every name found is a valid page name, and every valid page name
        /// reads back as itself, as a link and as a tag.
        #[test]
        fn names_read_back(text in "[ab\\[\\] #.`\n]{0,10}") {
            for span in ref_spans(&text) {
                prop_assert!(is_valid_name(&span.name), "{:?}", span.name);
            }
            if is_valid_name(&text) {
                prop_assert_eq!(names(&format!("[[{text}]]")), [text.clone()]);
                prop_assert_eq!(names(&tag_text(&text)), [text.clone()]);
            }
        }

        /// Suggestions and links follow one rule: closing the link being
        /// typed gives a link at the same place, with the same name.
        #[test]
        fn the_typed_link_is_the_link_once_closed(text in "[ab\\[\\] #.`\n]{0,10}") {
            let Some(typed) = typed_link(&text, text.len()) else { return Ok(()); };
            let name = typed.name.trim();
            if !is_valid_name(name) {
                return Ok(());
            }
            let closed = match typed.form {
                LinkForm::Tag => text.clone(),
                LinkForm::Brackets | LinkForm::TagBrackets => format!("{text}]]"),
            };
            let found = ref_spans(&closed).into_iter().find(|s| s.range.start == typed.start);
            prop_assert_eq!(found.map(|s| s.name), Some(name.to_string()));
        }
    }
}
