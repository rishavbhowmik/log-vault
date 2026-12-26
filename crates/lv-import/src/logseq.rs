//! Logseq's file-graph "Export graph → EDN": `{:version 1 :blocks (…)}`.
//! See docs/concepts.md, "Import".

use std::collections::{HashMap, HashSet};

use lv_core::{
    Block, Uuid, is_journal_name, is_valid_name, map_refs, name_key, ref_spans, stored_form,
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
