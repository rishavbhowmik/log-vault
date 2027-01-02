//! Logseq's file-graph "Export graph → EDN": `{:version 1 :blocks (…)}`.
//! See docs/concepts.md, "Import".

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::ops::Range;

use lv_core::{
    Block, Uuid, block_refs, file_ref_text, file_refs, is_journal_name, is_valid_name, map_refs,
    name_key, ref_spans, stored_form, with_label,
};
use lv_edn::Value;

use crate::dates::journal_format;
use crate::{ImportError, Imported, ImportedPage};

/// Keys that only DB-graph exports have at the top.
const DB_GRAPH_KEYS: [&str; 4] = [
    "logseq.db.sqlite.export/graph-format",
    "logseq.db.sqlite.export/export-type",
    "datoms",
    "pages-and-blocks",
];

/// Reads the text of an export file.
///
/// # Errors
/// The text is not EDN, or not a Logseq file-graph export.
pub fn read(text: &str) -> Result<Imported, ImportError> {
    let root = lv_edn::parse(text).map_err(ImportError::NotEdn)?;
    if DB_GRAPH_KEYS.iter().any(|key| root.get(key).is_some()) {
        return Err(ImportError::DbGraph);
    }
    let (Some(Value::Int(1)), Some(pages)) = (
        root.get("version"),
        root.get("blocks").and_then(Value::items),
    ) else {
        return Err(ImportError::NotLogseq);
    };

    // As written in the file, except that names are made storable.
    let mut raw: Vec<ImportedPage> = Vec::new();
    let mut skipped = 0;
    for page in pages {
        match page.get("block/page-name").and_then(Value::as_str) {
            Some(name) => raw.push(ImportedPage {
                name: storable(name),
                blocks: page_blocks(page),
            }),
            None => skipped += 1,
        }
    }
    name_the_nameless(&mut raw);

    let names = Names::collect(&raw);
    let mut pages: Vec<ImportedPage> = Vec::new();
    let mut position: HashMap<String, usize> = HashMap::new();
    for page in raw {
        let name = names.of(&page.name).to_string();
        let blocks = page.blocks.into_iter().map(|block| Block {
            id: block.id,
            depth: block.depth,
            content: map_refs(&block.content, |written| {
                let name = names.of(written);
                (name != written).then(|| name.to_string())
            })
            .unwrap_or(block.content),
        });
        let blocks = blocks.map(|block| Block {
            content: links_with_text(block.content),
            ..block
        });
        // Pages that end up with one name become one page, in file order.
        let at = *position.entry(name.clone()).or_insert(pages.len());
        if at == pages.len() {
            pages.push(ImportedPage {
                name,
                blocks: Vec::new(),
            });
        }
        pages[at].blocks.extend(blocks);
    }
    let mut ids: HashSet<Uuid> = HashSet::new();
    for page in &mut pages {
        drop_empty_leaves(&mut page.blocks);
        // Store what the editor would store for this text, so that opening
        // and saving an imported page changes nothing.
        page.blocks = stored_form(&page.blocks);
        // One id, one block: the first one with it keeps it.
        for block in &mut page.blocks {
            block.id = block.id.filter(|id| ids.insert(*id));
        }
    }
    Ok(Imported { pages, skipped })
}

/// Logseq writes a link with its own text as `[text](((id)))` or
/// `[text]([[page]])`. Here it is `[text]((id))` and `[text]((page))`.
fn links_with_text(mut content: String) -> String {
    let blocks = block_refs(&content).into_iter().map(|link| link.range);
    let pages = ref_spans(&content).into_iter().map(|link| link.range);
    let mut links: Vec<Range<usize>> = blocks.chain(pages).collect();
    // From the end, so that the places before a change stay right.
    links.sort_by_key(|link| Reverse(link.start));
    for link in links {
        let Some((start, label)) = label_before(&content[..link.start]) else {
            continue;
        };
        if !content[link.end..].starts_with(')') {
            continue;
        }
        if let Some(new) = with_label(&content[link.clone()], label) {
            content.replace_range(start..=link.end, &new);
        }
    }
    content
}

/// The `[text](` that `before` ends with: where it starts, and the text. Not
/// that of an image, `![text](`.
fn label_before(before: &str) -> Option<(usize, &str)> {
    let before = before.strip_suffix("](")?;
    let start = before.rfind('[')?;
    let label = &before[start + 1..];
    (!label.trim().is_empty() && !before[..start].ends_with('!')).then_some((start, label))
}

/// Logseq keeps files in the folder `assets` of a graph and links to them by
/// path: `![text](../assets/tree_1798530634613_0.jpg)`, without the `!` for
/// most that are not images. Here a file is not a path but a thing of its
/// own, so each such link becomes a reference: `[text]((file:id))`.
///
/// `file` gives the id of the file at a path inside `assets`, or `None` if
/// there is no such file. Then the link stays as it is written.
pub fn link_files(pages: &mut [ImportedPage], mut file: impl FnMut(&str) -> Option<Uuid>) {
    for block in pages.iter_mut().flat_map(|page| &mut page.blocks) {
        // From the end, so that the places before a change stay right.
        let mut end = block.content.len();
        while let Some(at) = block.content[..end].rfind(ASSET_OPEN) {
            end = at;
            let Some(link) = asset_link(&block.content, at) else {
                continue;
            };
            // In code nothing is a link. The rule for that is the core's.
            let linked = |id: Uuid| {
                let target = file_ref_text(id);
                let new = with_label(&target, link.text).unwrap_or(target);
                let mut content = block.content.clone();
                content.replace_range(link.range.clone(), &new);
                let start = link.range.start;
                let read = file_refs(&content).iter().any(|f| f.range.start == start);
                read.then_some(content)
            };
            if linked(Uuid::nil()).is_some()
                && let Some(content) = file(link.path).and_then(linked)
            {
                end = link.range.start;
                block.content = content;
            }
        }
    }
}

/// The middle of a link to a file: the end of its text, and the start of its
/// path. Pages are files in a folder beside `assets`.
const ASSET_OPEN: &str = "](../assets/";

/// A link to a file, as Logseq writes it.
struct AssetLink<'a> {
    /// The whole link, with its `!` and the size of an image.
    range: Range<usize>,
    text: &'a str,
    /// Inside the folder `assets`.
    path: &'a str,
}

/// The link whose [`ASSET_OPEN`] is at `at`. Brackets in its text and in its
/// path come in pairs. `None` if it has no start or no end on its line, or
/// if the path leads out of `assets`.
fn asset_link(content: &str, at: usize) -> Option<AssetLink<'_>> {
    let line = content[..at].rfind('\n').map_or(0, |end| end + 1);
    let mut open = 1;
    let start = content[line..at].rfind(|c| {
        open += match c {
            ']' => 1,
            '[' => -1,
            _ => 0,
        };
        open == 0
    })? + line;
    let path_start = at + ASSET_OPEN.len();
    let mut open = 1;
    let path_len = content[path_start..].find(|c| {
        open += match c {
            '(' => 1,
            ')' => -1,
            _ => 0,
        };
        open == 0 || c == '\n'
    })?;
    let path = &content[path_start..path_start + path_len];
    let inside = path.split('/').all(|part| !matches!(part, "" | "." | ".."));
    let after = content[path_start + path_len..].strip_prefix(')')?;
    // An image that was resized: `{:height 300, :width 400}`.
    let sized = after.starts_with("{:height ") || after.starts_with("{:width ");
    let size = if sized { after.find('}')? + 1 } else { 0 };
    let image = content[..start].ends_with('!');
    inside.then(|| AssetLink {
        range: start - usize::from(image)..path_start + path_len + 1 + size,
        text: &content[start + 1..at],
        path,
    })
}

/// The name a file had before Logseq put it into `assets`, where it added the
/// time and a number: `tree_1798530634613_0.jpg` was `tree.jpg`.
#[must_use]
pub fn file_name(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    let (stem, end) = name.rfind('.').map_or((name, ""), |dot| name.split_at(dot));
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    let mut parts = stem.rsplitn(3, '_');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(number), Some(time), Some(first))
            if digits(number) && digits(time) && time.len() == 13 && !first.is_empty() =>
        {
            format!("{first}{end}")
        }
        _ => name.to_string(),
    }
}

/// The final name of every page and reference of an export.
struct Names {
    /// The key of a name → its place in `names`.
    index: HashMap<String, usize>,
    names: Vec<String>,
}

impl Names {
    fn collect(pages: &[ImportedPage]) -> Self {
        // Names ignore case, in Logseq and here. The first spelling met, in
        // file order, is the one kept, and every link is written with it.
        let mut index = HashMap::new();
        let mut names: Vec<String> = Vec::new();
        let mut meet = |name: &str| {
            index.entry(name_key(name)).or_insert_with(|| {
                names.push(name.to_string());
                names.len() - 1
            });
        };
        for page in pages {
            meet(&page.name);
            for block in &page.blocks {
                for reference in ref_spans(&block.content) {
                    meet(&reference.name);
                }
            }
        }
        // Journals get log-vault's own name, the date.
        if let Some(format) = journal_format(&names) {
            for name in names.iter_mut().filter(|name| !is_journal_name(name)) {
                if let Some(date) = format.parse(name) {
                    *name = date.to_string();
                }
            }
        }
        Self { index, names }
    }

    fn of<'a>(&'a self, written: &'a str) -> &'a str {
        match self.index.get(&name_key(written)) {
            Some(at) => &self.names[*at],
            None => written,
        }
    }
}

/// A page name log-vault can hold. May be empty. Line breaks become
/// spaces. A name that is then allowed is kept as written; only one that
/// is not has its `[` and `]` made round.
fn storable(name: &str) -> String {
    let name = name.replace(['\n', '\r'], " ");
    let name = name.trim();
    if name.is_empty() || is_valid_name(name) {
        return name.to_string();
    }
    name.replace('[', "(").replace(']', ")")
}

/// Names pages with an empty name `Untitled`, `Untitled (2)`, …, skipping
/// names the export already uses.
fn name_the_nameless(pages: &mut [ImportedPage]) {
    if pages.iter().all(|page| !page.name.is_empty()) {
        return;
    }
    let mut taken: HashSet<String> = HashSet::new();
    for page in pages.iter() {
        taken.insert(name_key(&page.name));
        for block in &page.blocks {
            taken.extend(ref_spans(&block.content).iter().map(|r| name_key(&r.name)));
        }
    }
    let mut number = 1;
    for page in pages.iter_mut().filter(|page| page.name.is_empty()) {
        loop {
            let name = match number {
                1 => "Untitled".to_string(),
                n => format!("Untitled ({n})"),
            };
            number += 1;
            if taken.insert(name_key(&name)) {
                page.name = name;
                break;
            }
        }
    }
}

fn children(of: &Value) -> &[Value] {
    of.get("block/children")
        .and_then(Value::items)
        .unwrap_or(&[])
}

/// A page's blocks, in document order: its properties (if any) as a first
/// block, then its tree of blocks.
fn page_blocks(page: &Value) -> Vec<Block> {
    let mut blocks = Vec::new();
    let properties = property_lines(page);
    if !properties.is_empty() {
        blocks.push(Block {
            id: None,
            depth: 0,
            content: properties.join("\n"),
        });
    }
    // Depth first, without recursion: the levels still to finish.
    let mut levels = vec![children(page)];
    while let Some(level) = levels.last_mut() {
        let Some((block, rest)) = level.split_first() else {
            levels.pop();
            continue;
        };
        *level = rest;
        let content = block.get("block/content").and_then(Value::as_str);
        let mut lines = vec![now_is_doing(content.unwrap_or("").replace("\r\n", "\n"))];
        lines.extend(property_lines(block));
        blocks.push(Block {
            id: block_id(block),
            depth: levels.len() - 1,
            content: lines.join("\n"),
        });
        levels.push(children(block));
    }
    blocks
}

/// The id Logseq gave a block: `:block/id #uuid "…"`. Block references point
/// at it. `None` if there is none that can be read.
fn block_id(block: &Value) -> Option<Uuid> {
    match block.get("block/id")? {
        Value::Tagged(tag, id) if tag.name == "uuid" => Uuid::try_parse(id.as_str()?).ok(),
        _ => None,
    }
}

/// Logseq's NOW is the DOING of its other set of task words. The words both
/// apps have are kept as they are: they are read the same here.
fn now_is_doing(content: String) -> String {
    match content.strip_prefix("NOW") {
        Some(rest) if rest.is_empty() || rest.starts_with(char::is_whitespace) => {
            format!("DOING{rest}")
        }
        _ => content,
    }
}

/// Logseq takes `key:: value` lines out of the text and exports them as a
/// map. This writes them back as text.
fn property_lines(of: &Value) -> Vec<String> {
    let Some(Value::Map(properties)) = of.get("block/properties") else {
        return Vec::new();
    };
    let mut lines = Vec::new();
    for (key, value) in properties {
        let key = match key {
            Value::Keyword(name) => name.name.clone(),
            Value::Str(text) => text.clone(),
            other => other.to_string(),
        };
        // Logseq's own bookkeeping, not the user's text.
        if key == "id" || key == "collapsed" {
            continue;
        }
        let value = match value {
            Value::Str(text) => text.clone(),
            // In Logseq these were page references.
            Value::Set(items) | Value::List(items) | Value::Vector(items) => items
                .iter()
                .map(|item| match item {
                    Value::Str(name) => format!("[[{}]]", storable(name)),
                    other => other.to_string(),
                })
                .collect::<Vec<_>>()
                .join(", "),
            other => other.to_string(),
        };
        lines.push(format!("{key}:: {value}"));
    }
    lines
}

/// Removes blocks without text and without children. Logseq leaves many.
fn drop_empty_leaves(blocks: &mut Vec<Block>) {
    // Backwards, so a block whose children were all dropped goes too.
    let mut kept: Vec<Block> = Vec::with_capacity(blocks.len());
    for block in blocks.drain(..).rev() {
        let has_child = kept.last().is_some_and(|next| next.depth > block.depth);
        if has_child || !block.content.trim().is_empty() {
            kept.push(block);
        }
    }
    kept.reverse();
    *blocks = kept;
}
