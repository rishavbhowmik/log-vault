//! References (links) inside block content: `[[page]]`, `#tag` and
//! `#[[Multi word]]`, block references: `((block id))`, and file references:
//! `((file:file id))`. Each of the last two, and a page, can be linked to with
//! a text of its own: `[text]((id))`, `[text]((page))`. Also the page-name and
//! journal-name rules.

use chrono::NaiveDate;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use uuid::Uuid;

use crate::task::plain_state;

/// One link: `[[name]]`, `#name`, `#[[name]]`, `[text]((name))`, or a task
/// state as a plain word at the start of a block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefSpan {
    /// Byte range of the whole link, with its brackets or `#`.
    pub range: Range<usize>,
    /// Where the text of `[text]((name))` is.
    pub label: Option<Range<usize>>,
    /// The trimmed page name.
    pub name: String,
}

/// One block reference: `((block id))` or `[text]((block id))`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockRef {
    /// Byte range of the whole reference, with its brackets.
    pub range: Range<usize>,
    /// Where its own text is, if it has one.
    pub label: Option<Range<usize>>,
    /// The block it points at. That block may not exist.
    pub id: Uuid,
}

/// One file reference: `((file:file id))` or `[text]((file:file id))`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRef {
    /// Byte range of the whole reference, with its brackets.
    pub range: Range<usize>,
    /// Where its own text is, if it has one.
    pub label: Option<Range<usize>>,
    /// The file it points at. That file may not exist.
    pub id: Uuid,
}

/// What one scan of a text finds.
#[derive(Default)]
struct Found {
    links: Vec<RefSpan>,
    blocks: Vec<BlockRef>,
    files: Vec<FileRef>,
    web: Vec<Range<usize>>,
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
    /// `((block id))`. While it is typed, words of the block stand in it.
    Block,
    /// `((file:file id))`. While it is typed, words of the file's name do.
    File,
    /// The `((…))` of `[text]((…))`: a page or a block.
    Labelled,
}

impl LinkForm {
    /// What ends a link of this form. Nothing for a tag.
    #[must_use]
    pub fn close(self) -> &'static str {
        match self {
            Self::Brackets | Self::TagBrackets => "]]",
            Self::Tag => "",
            Self::Block | Self::File | Self::Labelled => "))",
        }
    }
}

/// A link that is being typed, up to the cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedLink {
    /// Where the link starts in the text: its `[[`, `#` or `((`. The `[text]`
    /// before a `((` is not part of what is being typed.
    pub start: usize,
    pub form: LinkForm,
    /// The name so far, or the words to find a block or a file by.
    pub name: String,
}

/// Finds every reference in `content`, the text of one block, skipping
/// inline code and fenced code. A task state written as a plain word at its
/// start (`TODO buy milk`) is one too.
#[must_use]
pub fn ref_spans(content: &str) -> Vec<RefSpan> {
    let mut spans: Vec<RefSpan> = plain_state(content).into_iter().collect();
    spans.extend(scan(content).links);
    spans
}

/// Finds every block reference in `content`, the text of one block:
/// `((id))`, with nothing else inside. Not in code, and not in a page link.
#[must_use]
pub fn block_refs(content: &str) -> Vec<BlockRef> {
    scan(content).blocks
}

/// Finds every file reference in `content`, by the same rules as block
/// references: `((file:id))`, with nothing else inside.
#[must_use]
pub fn file_refs(content: &str) -> Vec<FileRef> {
    scan(content).files
}

/// Finds every web address in `content`, the text of one block: where each
/// one is. Not in code, and not in a page link.
#[must_use]
pub fn web_links(content: &str) -> Vec<Range<usize>> {
    scan(content).web
}

/// The reference to a block, as it is written in a text.
#[must_use]
pub fn block_ref_text(id: Uuid) -> String {
    format!("(({id}))")
}

/// The reference to a file, as it is written in a text.
#[must_use]
pub fn file_ref_text(id: Uuid) -> String {
    format!("{FILE_REF_OPEN}{id}))")
}

/// The part of `[text]((name))` that points at the page `name`. `None` for a
/// name that would not read back: one with `((` or `))` in it, one that starts
/// with `(` or `file:`, and an id.
#[must_use]
pub fn page_target_text(name: &str) -> Option<String> {
    let target = format!("(({name}))");
    let (len, inside) = read_target(&target)?;
    (len == target.len() && inside == Target::Page(name.to_string())).then_some(target)
}

/// The link `link`, which is one whole link, with another text of its own:
/// `[label]((…))`. Without a label it is `((id))`, `((file:id))` or
/// `[[name]]`. `None` if there is no such form.
#[must_use]
pub fn with_label(link: &str, label: &str) -> Option<String> {
    let label = label.trim();
    let found = scan(link);
    let whole = 0..link.len();
    let target = if let Some(block) = found.blocks.iter().find(|b| b.range == whole) {
        block_ref_text(block.id)
    } else if let Some(file) = found.files.iter().find(|f| f.range == whole) {
        file_ref_text(file.id)
    } else {
        let page = found.links.iter().find(|l| l.range == whole)?;
        if label.is_empty() {
            return Some(format!("[[{}]]", page.name));
        }
        page_target_text(&page.name)?
    };
    if label.is_empty() {
        return Some(target);
    }
    is_label(label).then(|| format!("[{label}]{target}"))
}

/// Every link but a task state, and every web address.
fn scan(content: &str) -> Found {
    let mut found = Found::default();
    for (start, line) in text_lines(content) {
        scan_line(line, line.len(), start, &mut found);
    }
    found
}

/// The link the cursor is in the middle of typing, if any. `at` is the
/// cursor's position in `text`. Read by the same rules as `ref_spans`:
/// nothing is being typed inside code, or after a tag has ended.
#[must_use]
pub fn typed_link(text: &str, at: usize) -> Option<TypedLink> {
    let (start, line) =
        text_lines(text).find(|(start, line)| (*start..=start + line.len()).contains(&at))?;
    scan_line(line, at - start, start, &mut Found::default())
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

/// Reads `line` up to `end`: adds what it finds to `found`, and gives
/// the link still being typed at `end`, if any. `offset` is where the line
/// starts in the whole text.
fn scan_line(line: &str, end: usize, offset: usize, found: &mut Found) -> Option<TypedLink> {
    let head = &line[..end];
    let bytes = head.as_bytes();
    // An unclosed `[[`: where it is, and whether a `#` makes it a tag.
    let mut open: Option<(usize, bool)> = None;
    // An unclosed `((`, and where the last text that a `#` could make a tag
    // ends: a reference written in it would be part of the tag.
    let mut open_block = None;
    let mut tag_text_end = 0;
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
                found.links.push(RefSpan {
                    range: offset + i..offset + i + len,
                    label: None,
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
        } else if matches!(bytes[i], b'[' | b'(')
            && let Some(len) = read_reference(&head[i..], offset + i, found)
        {
            i += len;
            continue;
        } else if bytes[i..].starts_with(b"((") {
            // The innermost one, as for `[[`. In a page link it is part of
            // the name.
            if open.is_none() && i >= tag_text_end && !head[i + 2..].contains("))") {
                open_block = Some(i);
            }
        } else if bytes[i] == b'h'
            && let Some(len) = web_length(head, i)
        {
            found.web.push(offset + i..offset + i + len);
            i += len;
            continue;
        } else if bytes[i] == b'#' && starts_tag(i) {
            if let Some((len, name)) = tag_name(&head[i + 1..]) {
                let stop = i + 1 + len;
                if stop == end && !bytes[i + 1..].starts_with(b"[[") {
                    typed_tag = Some((i, name.clone()));
                }
                found.links.push(RefSpan {
                    range: offset + i..offset + stop,
                    label: None,
                    name,
                });
                let after = &head[stop..];
                tag_end = Some(end - after.trim_start_matches(TAG_TAIL).len());
                i = stop;
                continue;
            }
            tag_text_end = i + 1 + tag_length(&head[i + 1..]);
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
    if let Some(at) = open_block {
        let (form, words) = typed_reference(head, at);
        return Some(TypedLink {
            start: offset + at,
            form,
            name: words.to_string(),
        });
    }
    typed_tag.map(|(at, name)| TypedLink {
        start: offset + at,
        form: LinkForm::Tag,
        name,
    })
}

/// What is being typed at the `((` at `at`, and the words to find it by.
fn typed_reference(head: &str, at: usize) -> (LinkForm, &str) {
    let typed = &head[at..];
    if let Some(words) = typed.strip_prefix(FILE_REF_OPEN) {
        return (LinkForm::File, words);
    }
    let before = head[..at].strip_suffix(']');
    let label = before.and_then(|before| before.rsplit_once('['));
    let form = if label.is_some_and(|(_, label)| is_label(label)) {
        LinkForm::Labelled
    } else {
        LinkForm::Block
    };
    (form, &typed[2..])
}

/// How many characters an id has.
const ID_LEN: usize = 36;

/// What a file reference starts with.
const FILE_REF_OPEN: &str = "((file:";

/// What a `((…))` points at.
#[derive(Debug, PartialEq, Eq)]
enum Target {
    Block(Uuid),
    File(Uuid),
    /// Only after a `[text]`.
    Page(String),
}

/// Reads a `((…))` or a `[text]((…))` at the start of `text`, adds it to
/// `found`, and gives its length. `at` is where it is in the whole text.
/// Without a text of its own, a name in `(( ))` is plain text.
fn read_reference(text: &str, at: usize, found: &mut Found) -> Option<usize> {
    let (label, before) = if text.starts_with('[') {
        let end = text.find(']')?;
        if !is_label(&text[1..end]) {
            return None;
        }
        (Some(at + 1..at + end), end + 1)
    } else {
        (None, 0)
    };
    let (len, target) = read_target(&text[before..])?;
    let range = at..at + before + len;
    match target {
        Target::Block(id) => found.blocks.push(BlockRef { range, label, id }),
        Target::File(id) => found.files.push(FileRef { range, label, id }),
        Target::Page(_) if label.is_none() => return None,
        Target::Page(name) => found.links.push(RefSpan { range, label, name }),
    }
    Some(before + len)
}

/// Reads the `((…))` at the start of `text`: its length, and what is in it.
/// An id comes first, then `file:` and an id, then the name of a page. As
/// in a web address, a `)` that was opened in the name belongs to it.
fn read_target(text: &str) -> Option<(usize, Target)> {
    let id = |open: &str| {
        let rest = text.strip_prefix(open)?;
        let id = rest.as_bytes().get(..ID_LEN)?;
        let id = Uuid::try_parse_ascii(id).ok()?;
        let len = open.len() + ID_LEN + 2;
        rest[ID_LEN..].starts_with("))").then_some((len, id))
    };
    if let Some((len, id)) = id("((") {
        return Some((len, Target::Block(id)));
    }
    if text.starts_with(FILE_REF_OPEN) {
        return id(FILE_REF_OPEN).map(|(len, id)| (len, Target::File(id)));
    }
    let inside = text.strip_prefix("((")?;
    let mut end = inside.find("))")?;
    while inside[..end].matches('(').count() > inside[..end].matches(')').count()
        && inside[end + 2..].starts_with(')')
    {
        end += 1;
    }
    let name = inside[..end].trim();
    // `(((id)))` is how Logseq writes a block, not a page. And of two `((` the
    // inner one is the link, as for `[[`.
    let fits = !name.starts_with('(') && !name.contains("((") && is_valid_name(name);
    fits.then(|| (end + 4, Target::Page(name.to_string())))
}

/// Whether `text` can be the text of a `[text]((…))`.
fn is_label(text: &str) -> bool {
    !text.trim().is_empty() && !text.contains(['[', ']', '\n'])
}

/// The length of the web address that starts at position `i`, if one does:
/// `http://` or `https://`, up to white space or another link. Punctuation
/// at its end belongs to the sentence, and so does a closing bracket that
/// was not opened in it: `(see https://x.org/a_(b)).`
fn web_length(line: &str, i: usize) -> Option<usize> {
    let starts = ["https://", "http://"];
    let text = line.get(i..)?;
    let start = starts.iter().find(|start| text.starts_with(**start))?;
    if line[..i].ends_with(char::is_alphanumeric) {
        return None;
    }
    let rest = &text[start.len()..];
    let stop = |c: char| c.is_whitespace() || "<>\"`".contains(c);
    let mut address = &rest[..rest.find(stop).unwrap_or(rest.len())];
    // Links are found inside an address too, so it ends where one may start.
    for link in ["[[", "(("] {
        address = &address[..address.find(link).unwrap_or(address.len())];
    }
    loop {
        let unopened = |open, close| {
            address.ends_with(close)
                && address.matches(close).count() > address.matches(open).count()
        };
        let short = if unopened('(', ')') || unopened('[', ']') {
            &address[..address.len() - 1]
        } else {
            address.trim_end_matches(['.', ',', ';', ':', '!', '?', '\'', '*'])
        };
        if short == address {
            break;
        }
        address = short;
    }
    (!address.is_empty()).then_some(start.len() + address.len())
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
pub(crate) const TAG_TAIL: [char; 9] = [',', '.', ';', ':', '!', '?', ')', ']', '}'];

/// The link at the start of `text`, which starts with `[[`: how many bytes
/// it uses, and its name. The link ends at the first `]]`. Spaces around the
/// name are dropped. `None` if that is not a valid page name.
fn bracket_name(text: &str) -> Option<(usize, String)> {
    let close = text[2..].find("]]")?;
    let name = text[2..2 + close].trim();
    is_valid_name(name).then(|| (close + 4, name.to_string()))
}

/// How far the text of a tag can go: up to white space or the next `#`.
fn tag_length(after: &str) -> usize {
    after
        .find(|c: char| c.is_whitespace() || c == '#')
        .unwrap_or(after.len())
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
    let name = after[..tag_length(after)].trim_end_matches(TAG_TAIL);
    // `#[link](url)` is not a tag, so a plain tag holds no brackets.
    (!name.is_empty() && !name.contains(['[', ']'])).then(|| (name.len(), name.to_string()))
}

/// The set of page names `content` references.
#[must_use]
pub fn extract_refs(content: &str) -> BTreeSet<String> {
    ref_spans(content).into_iter().map(|s| s.name).collect()
}

/// Rewrites the references in `content` for a rename of the page `old` to
/// `new`: every reference to the page, whatever its case, and to the pages
/// under it (see `moved`). Each keeps the form it was written in (see
/// `map_refs`). `None` if nothing changed.
#[must_use]
pub fn rewrite_refs(content: &str, old: &str, new: &str) -> Option<String> {
    map_refs(content, |name| moved(name, old, new))
}

/// Replaces each reference for which `rename` gives a new name. The link
/// is written again in the form it had: `[[new]]` stays `[[ ]]`, `#new`
/// stays a tag (`#[[Multi word]]` for a name with spaces), and the right
/// amount of the original text is replaced so spacing around it is kept.
/// A task state written as a plain word is left as it is: it has one spelling.
/// `None` if nothing changed.
pub fn map_refs(content: &str, mut rename: impl FnMut(&str) -> Option<String>) -> Option<String> {
    let mut out = String::new();
    let mut last = 0;
    for span in scan(content).links {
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
/// directly, which a plain tag would swallow. `[text]((name))` keeps its
/// text, unless the name can't be written in that form: then it is `[[name]]`.
pub(crate) fn write_link(original: &str, name: &str) -> String {
    if original.starts_with('[') && !original.starts_with("[[") {
        // A link that works matters more than its text.
        let label = original.find(']').map_or("", |end| &original[1..end]);
        let link = format!("[[{name}]]");
        return with_label(&link, label).unwrap_or(link);
    }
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

/// The key of a page name. Two names with the same key are the same page.
/// It is the name in lower case, in every script that has case. Each
/// character is folded by itself, so the key of `a/b` is the key of `a`,
/// a `/`, and the key of `b`.
#[must_use]
pub fn name_key(name: &str) -> String {
    name.chars().flat_map(char::to_lowercase).collect()
}

/// The parent of a hierarchy name: `a/b` for `a/b/c`. A hierarchy name has
/// a `/` in it, and every part between the `/`s is not empty and has no
/// white space at its ends. `None` for any other name: there `/` is a plain
/// character.
#[must_use]
pub fn parent(name: &str) -> Option<&str> {
    let (parent, _) = name.rsplit_once('/')?;
    name.split('/')
        .all(|part| !part.is_empty() && part == part.trim())
        .then_some(parent)
}

/// Whether the page `name` is under the page `ancestor` in the hierarchy,
/// at any depth. Case is ignored, as for every page name.
#[must_use]
pub fn is_under(name: &str, ancestor: &str) -> bool {
    let key = name_key(ancestor);
    std::iter::successors(parent(name), |name| parent(name)).any(|name| name_key(name) == key)
}

/// The name that `name` gets when the page `old` is renamed to `new`: `new`
/// for the page itself, and for a page under it `new` followed by the rest
/// of its own name, as written. `None` if `name` is neither.
#[must_use]
pub fn moved(name: &str, old: &str, new: &str) -> Option<String> {
    if name_key(name) == name_key(old) {
        return Some(new.to_string());
    }
    if !is_under(name, old) {
        return None;
    }
    // The rest starts at the `/` after as many parts as `old` has.
    let (rest, _) = name.match_indices('/').nth(old.matches('/').count())?;
    Some(format!("{new}{}", &name[rest..]))
}

/// The rows of a hierarchy list: every page of `children` that is under
/// `under`, and every part on the way to one that has no page of its own.
/// Parents come before their children, and siblings are A→Z whatever the
/// case. Each row is how deep it is (0 right under `under`) and its full name.
#[must_use]
pub fn tree(under: &str, children: &[String]) -> Vec<(usize, String)> {
    let base = under.matches('/').count() + 1;
    // By the parts of the key, so a page sorts right before the pages under it.
    let mut rows: BTreeMap<Vec<String>, String> = BTreeMap::new();
    for child in children.iter().filter(|child| is_under(child, under)) {
        let ends = child.match_indices('/').map(|(at, _)| at);
        for end in ends.chain([child.len()]).skip(base) {
            let name = &child[..end];
            let parts = name_key(name).split('/').map(str::to_string).collect();
            if end == child.len() {
                // A page's own spelling wins over one met on the way to another.
                rows.insert(parts, name.to_string());
            } else {
                rows.entry(parts).or_insert_with(|| name.to_string());
            }
        }
    }
    rows.into_iter()
        .map(|(parts, name)| (parts.len() - base - 1, name))
        .collect()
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
    fn finds_file_references() {
        const ID: &str = "6b15846e-7042-4fae-a3b3-ab01d6725f89";
        let id = Uuid::try_parse(ID).unwrap();
        let written = file_ref_text(id);
        assert_eq!(written, format!("((file:{ID}))"));
        let text = format!("é {written}{written}\n(({ID}))");
        let found = file_refs(&text);
        assert_eq!(found.len(), 2);
        for file in found {
            assert_eq!((&text[file.range], file.id), (&*written, id));
        }
        // The two kinds are never taken for each other.
        assert_eq!(block_refs(&text).len(), 1);
        // Not in code, not in a page link, and with nothing else inside.
        for text in [
            format!("`{written}`"),
            format!("```\n{written}\n```"),
            format!("[[{written}]]"),
            format!("((file: {ID}))"),
            format!("((File:{ID}))"),
            format!("((file:{ID} ))"),
            format!("((file:{ID})"),
        ] {
            assert_eq!(file_refs(&text), [], "{text}");
        }
        assert_eq!(typed_link(&written, written.len()), None);
    }

    #[test]
    fn a_link_can_have_its_own_text() {
        const ID: &str = "6b15846e-7042-4fae-a3b3-ab01d6725f89";
        let id = Uuid::try_parse(ID).unwrap();
        let text = format!("é [my é]((Alicia Keys)) [b](({ID}))[f]((file:{ID}))[[P]](({ID}))");
        let page = &ref_spans(&text)[0];
        let label = |label: &Option<Range<usize>>| label.clone().map(|l| text[l].to_string());
        assert_eq!(&text[page.range.clone()], "[my é]((Alicia Keys))");
        assert_eq!(
            (&*page.name, label(&page.label)),
            ("Alicia Keys", Some("my é".into()))
        );
        let blocks = block_refs(&text);
        assert_eq!(&text[blocks[0].range.clone()], format!("[b](({ID}))"));
        assert_eq!(
            (blocks[0].id, label(&blocks[0].label)),
            (id, Some("b".into()))
        );
        // A page link before a reference is not its text.
        assert_eq!((label(&blocks[1].label), names(&text).len()), (None, 2));
        assert_eq!(label(&file_refs(&text)[0].label), Some("f".into()));

        // Brackets in a name, and around the link.
        assert_eq!(names("[x]((Yoga (plan)))"), ["Yoga (plan)"]);
        assert_eq!(names("([x]((Yoga)))"), ["Yoga"]);
        assert_eq!(names("[x](( a )) [ ]((b)) []((c)) [x] ((d)) ((e))"), ["a"]);
        for plain in [
            "`[x]((a))`".to_string(),
            "[x](a)".into(),
            "[x](())".into(),
            "[x](( (a)))".into(),
            "[x]((a ((b))".into(),
            "[x]((file:a))".into(),
            "[x\ny]((a))".into(),
            format!("[x]((({ID})))"),
        ] {
            assert_eq!(names(&plain), [""; 0], "{plain}");
        }

        // A rename keeps the text, or the link if the name does not fit.
        let renamed = |new: &str| rewrite_refs("see [x]((a/b))", "a", new).unwrap();
        assert_eq!(renamed("c (d)"), "see [x]((c (d)/b))");
        assert_eq!(renamed("c))"), "see [[c))/b]]");
        assert_eq!(renamed("(c"), "see [[(c/b]]");

        // Another text, and none.
        let block = block_ref_text(id);
        assert_eq!(with_label(&block, " x "), Some(format!("[x]{block}")));
        assert_eq!(with_label(&format!("[x]{block}"), ""), Some(block.clone()));
        assert_eq!(with_label("[[a]]", "x").as_deref(), Some("[x]((a))"));
        assert_eq!(with_label("[x]((a))", "").as_deref(), Some("[[a]]"));
        for (link, label) in [("[[a]]", "x]"), ("[[a))]]", "x"), ("a", "x")] {
            assert_eq!(with_label(link, label), None);
        }

        // Typed after a text, a page or a block is meant.
        let form = |text: &str| typed_link(text, text.len()).map(|t| (t.start, t.form, t.name));
        assert_eq!(form("[x]((al"), Some((3, LinkForm::Labelled, "al".into())));
        assert_eq!(form("[x]((file:al"), Some((3, LinkForm::File, "al".into())));
        assert_eq!(form("[[x]]((al"), Some((5, LinkForm::Block, "al".into())));
        assert_eq!(form("[x]((al))"), None);
    }

    #[test]
    fn finds_block_references() {
        const ID: &str = "6b15846e-7042-4fae-a3b3-ab01d6725f89";
        let id = Uuid::try_parse(ID).unwrap();
        let found = |content: &str| -> Vec<String> {
            let refs = block_refs(content);
            assert!(refs.iter().all(|r| r.id == id), "{content}");
            refs.into_iter()
                .map(|r| content[r.range].to_string())
                .collect()
        };
        let written = block_ref_text(id);
        assert_eq!(written, format!("(({ID}))"));
        let upper = format!("(({}))", ID.to_uppercase());
        // Anywhere in the text, on any line, and right beside each other.
        // The last one is how Logseq gives a reference a text: not our form.
        assert_eq!(
            found(&format!("é{written}{upper}x\n[label]({written})")),
            [written.clone(), upper, written.clone()]
        );
        // Code, a page link, and anything that is not exactly an id.
        for text in [
            format!("`{written}`"),
            format!("```\n{written}\n```"),
            format!("[[{written}]]"),
            format!("(( {ID}))"),
            format!("(({ID})"),
            format!("(({}))", ID.replace('-', "")),
            format!("(({}))", &ID[1..]),
            format!("(({}))", ID.replace("6b", "xx")),
            "(( (()) ((é".to_string(),
        ] {
            assert_eq!(found(&text), [] as [&str; 0], "{text}");
        }
        // It hides no page link, and a rename leaves it as it is.
        let mixed = format!("[[A]] {written} #A");
        assert_eq!(names(&mixed), ["A", "A"]);
        assert_eq!(
            rewrite_refs(&mixed, "A", "B"),
            Some(format!("[[B]] {written} #B"))
        );
    }

    #[test]
    fn finds_web_links() {
        let found = |content: &str| -> Vec<String> {
            let links = web_links(content).into_iter();
            links.map(|range| content[range].to_string()).collect()
        };
        for (text, expected) in [
            (
                "é https://x.org/a?b=c#d, http://y.org.",
                vec!["https://x.org/a?b=c#d", "http://y.org"],
            ),
            (
                "[label](https://x.org) (see https://x.org/a_(b)).",
                vec!["https://x.org", "https://x.org/a_(b)"],
            ),
            (
                "<https://x.org>\n**https://y.org/é**",
                vec!["https://x.org", "https://y.org/é"],
            ),
            (
                "`https://x.org` [[https://x.org]] xhttps://x.org https:// http",
                vec![],
            ),
            ("```\nhttps://x.org\n```", vec![]),
        ] {
            assert_eq!(found(text), expected, "{text}");
        }
        // The other links are found as if it were not there.
        let text = "https://x.org/[[A]] #b https://x.org/#c";
        assert_eq!(names(text), ["A", "b"]);
        assert_eq!(found(text), ["https://x.org/", "https://x.org/#c"]);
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
        // A block. A tag in it is one of the words; a page link in it is typed
        // first; and in a page link it is part of the name.
        let block = |start, words: &str| Some((start, LinkForm::Block, words.to_string()));
        assert_eq!(typed("see (("), block(4, ""));
        assert_eq!(typed("é ((buy #milk"), block(3, "buy #milk"));
        assert_eq!(typed("((a)) (((b (c) d"), block(7, "b (c) d"));
        assert_eq!(typed("((a [[B]] c"), block(0, "a [[B]] c"));
        // With `file:` right after it, a file.
        let file = |start, words: &str| Some((start, LinkForm::File, words.to_string()));
        assert_eq!(typed("é ((file:"), file(3, ""));
        assert_eq!(typed("((file: plan.p"), file(0, " plan.p"));
        assert_eq!(typed("((file"), block(0, "file"));
        assert_eq!(typed("(( file:a"), block(0, " file:a"));
        assert_eq!(typed("((a [[B"), Some((4, LinkForm::Brackets, "B".into())));
        assert_eq!(
            typed("[[f((x"),
            Some((0, LinkForm::Brackets, "f((x".into()))
        );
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
            "```\n((co",
            "((a)) b",
            "#((a[",
            "(a (b",
        ] {
            assert_eq!(typed(text), None, "{text}");
        }
        // Inside inline code that is closed after the cursor.
        assert_eq!(typed_link("`[[co`", 5), None);
        assert_eq!(typed_link("`((co`", 5), None);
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
    fn rewrites_only_links_to_that_page() {
        assert_eq!(
            rewrite_refs("[[Rust]] [[rusty]] `[[Rust]]` [[ Rust ]]", "Rust", "Go").as_deref(),
            Some("[[Go]] [[rusty]] `[[Rust]]` [[Go]]")
        );
        // Whatever the case of the link, also for a rename that only changes case.
        assert_eq!(
            rewrite_refs("[[rust]] #RUST [[Rust]]", "Rust", "rust").as_deref(),
            Some("[[rust]] #rust [[rust]]")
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

    #[test]
    fn names_ignore_case() {
        assert_eq!(name_key("Rust"), name_key("rUST"));
        assert_eq!(name_key("ΑΘΗΝΑ"), name_key("αθηνα"));
        assert_eq!(name_key("МОСКВА"), name_key("москва"));
        // No case to fold.
        assert_eq!(name_key("हिन्दी"), "हिन्दी");
        assert_ne!(name_key("Rust"), name_key("Rusty"));
    }

    #[test]
    fn hierarchy_is_read_from_the_name() {
        assert_eq!(parent("a/b/c"), Some("a/b"));
        assert_eq!(parent("a/b"), Some("a"));
        for plain in ["a", "a / b", "a//b", "/a", "a/", "a/ b/c", ""] {
            assert_eq!(parent(plain), None, "{plain}");
        }
        assert!(is_under("Projects/X/y", "projects") && is_under("a/b/c", "A/B"));
        assert!(!is_under("ab", "a") && !is_under("a", "a") && !is_under("a b/c", "a"));
        assert!(!is_under("a/ b", "a"));
    }

    #[test]
    fn a_rename_takes_the_pages_under_it_along() {
        assert_eq!(moved("A", "a", "z").as_deref(), Some("z"));
        assert_eq!(moved("a/B/c", "A", "z").as_deref(), Some("z/B/c"));
        assert_eq!(moved("a/b/c", "a/b", "x").as_deref(), Some("x/c"));
        assert_eq!(moved("a/b", "a", "a/b").as_deref(), Some("a/b/b"));
        assert_eq!(moved("ab", "a", "z"), None);
        assert_eq!(moved("a", "a/b", "z"), None);
        assert_eq!(
            rewrite_refs("[[a]] [[A/b]] #a/c [[ab]]", "a", "x y").as_deref(),
            Some("[[x y]] [[x y/b]] #[[x y/c]] [[ab]]")
        );
    }

    #[test]
    fn a_hierarchy_list_is_a_tree() {
        let children = ["a/b c", "A/b/c", "a/b", "a/d/e/f", "ab", "x/y"].map(String::from);
        let rows = tree("a", &children);
        let rows: Vec<(usize, &str)> = rows
            .iter()
            .map(|(depth, name)| (*depth, name.as_str()))
            .collect();
        assert_eq!(
            rows,
            [
                (0, "a/b"),
                (1, "A/b/c"),
                (0, "a/b c"),
                // No page of its own, and neither has `a/d/e`.
                (0, "a/d"),
                (1, "a/d/e"),
                (2, "a/d/e/f"),
            ]
        );
        assert_eq!(
            tree("a/d", &children),
            [(0, "a/d/e".to_string()), (1, "a/d/e/f".to_string())]
        );
    }

    proptest! {
        /// Rename must retarget exactly the references to `old` and to the
        /// pages under it, nothing else.
        #[test]
        fn rewrite_agrees_with_extract(content in "(\\[\\[[abA/\\] ]{0,4}\\]\\]|#a|#A/b|#|,|\\.| |`|\\[|\\]|x|\n|```){0,12}") {
            let before = extract_refs(&content);
            let after = extract_refs(&rewrite_refs(&content, "a", "z").unwrap_or(content.clone()));
            let expected: BTreeSet<String> =
                before.iter().map(|n| moved(n, "a", "z").unwrap_or(n.clone())).collect();
            prop_assert_eq!(after, expected);
        }

        /// A page under `old` is under `new` after the rename, with the same
        /// number of parts below it. Its key starts with the key of `new`.
        #[test]
        fn moved_pages_stay_under(name in "[abA/ ]{0,8}", old in "[abA/]{1,4}") {
            let Some(to) = moved(&name, &old, "New") else { return Ok(()); };
            if name_key(&name) == name_key(&old) {
                prop_assert_eq!(to, "New");
            } else {
                prop_assert!(is_under(&to, "New"), "{}", to);
                let prefix = format!("{}/", name_key(&old));
                prop_assert!(name_key(&name).starts_with(&prefix));
                prop_assert_eq!(
                    name.matches('/').count() - old.matches('/').count(),
                    to.matches('/').count()
                );
            }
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
            if typed.form.close() == "))" || !is_valid_name(name) {
                return Ok(());
            }
            let closed = format!("{text}{}", typed.form.close());
            let found = ref_spans(&closed).into_iter().find(|s| s.range.start == typed.start);
            prop_assert_eq!(found.map(|s| s.name), Some(name.to_string()));
        }

        /// Every name that is written after a text reads back as itself.
        #[test]
        fn a_labelled_page_reads_back(name in "[ab()\\[\\] #`:]{1,8}") {
            if !is_valid_name(&name) { return Ok(()); }
            if let Some(link) = with_label(&format!("[[{name}]]"), "x") {
                prop_assert_eq!(names(&link), [name]);
            }
        }

        /// A block chosen for a `((` reads back as a reference to it.
        #[test]
        fn a_chosen_block_is_a_reference(text in "[ab\\[\\]() #`\n]{0,8}\\(\\([ab\\[\\]() #`]{0,5}") {
            let Some(typed) = typed_link(&text, text.len()) else { return Ok(()); };
            if typed.form == LinkForm::Block {
                let id = Uuid::from_u128(7);
                let written = format!("{}{}", &text[..typed.start], block_ref_text(id));
                let last = block_refs(&written).pop();
                prop_assert_eq!(last.map(|r| (r.range.start, r.id)), Some((typed.start, id)));
            }
        }
    }
}
