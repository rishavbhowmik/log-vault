//! What Dart can call.
#![forbid(unsafe_code)]

use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use log_vault::search::{date_in_words, find_all, journal_matches};
use log_vault::suggest::{MAX_OFFERS, Offers, Suggest};
use lv_core::{Block, LinkForm, Uuid, block_ref_text, block_refs, ref_spans, stored_form};
use lv_store::{BlockOffers, Db, Error, LinkedGroup};

/// One block of a page. `depth` 0 is the top level.
pub struct PageBlock {
    pub id: String,
    pub depth: u32,
    pub text: String,
}

/// A block on another page that links to the open one, with its children.
pub struct LinkedBlocks {
    /// The page it is on.
    pub source: String,
    /// The rows it is stored in. They change when it is saved.
    pub roots: Vec<i64>,
    /// The blocks above it, outermost first. Shown, not edited.
    pub above: Vec<String>,
    pub blocks: Vec<PageBlock>,
}

/// The first of the linked blocks of a page, and how many there are.
pub struct Linked {
    pub total: u32,
    pub first: Vec<LinkedBlocks>,
}

/// A link in a text. Places in a text are counted as Dart counts them.
pub struct LinkSpan {
    pub start: u32,
    pub end: u32,
    /// The id of a block, or the name of a page.
    pub to_block: bool,
    pub target: String,
}

/// What a block reference shows.
pub struct Target {
    pub id: String,
    pub text: String,
}

/// The link being typed at the cursor.
pub struct Typing {
    pub start: u32,
    pub query: String,
    pub block: bool,
}

/// A text after a suggestion was written into it.
pub struct Completed {
    pub text: String,
    pub cursor: u32,
}

pub struct PageFound {
    pub name: String,
    /// A journal's date in words.
    pub date: Option<String>,
}

pub struct TextFound {
    pub page: String,
    pub block: String,
    pub text: String,
    /// What matches: start and end, one after the other.
    pub marks: Vec<u32>,
}

pub struct Found {
    pub pages: Vec<PageFound>,
    pub more_pages: bool,
    pub texts: Vec<TextFound>,
    pub more_texts: bool,
}

pub struct BlocksOffered {
    pub blocks: Vec<TextFound>,
    /// Only the hottest blocks were looked at.
    pub only_hot: bool,
}

/// A place in `text` as Dart counts it: in UTF-16 units.
fn to_dart(text: &str, at: usize) -> u32 {
    u32::try_from(text[..at].encode_utf16().count()).unwrap_or(u32::MAX)
}

/// A place in `text` as Rust counts it: in bytes.
fn from_dart(text: &str, at: u32) -> usize {
    let mut units = 0;
    let found = text.char_indices().find(|(_, c)| {
        let here = units >= at as usize;
        units += c.len_utf16();
        here
    });
    found.map_or(text.len(), |(place, _)| place)
}

/// The links to pages and blocks in a block's text, in order.
#[flutter_rust_bridge::frb(sync)]
pub fn links(text: String) -> Vec<LinkSpan> {
    let span = |range: std::ops::Range<usize>, to_block, target| LinkSpan {
        start: to_dart(&text, range.start),
        end: to_dart(&text, range.end),
        to_block,
        target,
    };
    let pages = ref_spans(&text).into_iter();
    let blocks = block_refs(&text).into_iter();
    let mut links: Vec<LinkSpan> = pages
        .map(|found| span(found.range, false, found.name))
        .chain(blocks.map(|found| span(found.range, true, found.id.to_string())))
        .collect();
    links.sort_by_key(|link| link.start);
    links
}

/// The link that is being typed at the cursor, if any.
#[flutter_rust_bridge::frb(sync)]
pub fn typing(text: String, at: u32) -> Option<Typing> {
    let typed = lv_core::typed_link(&text, from_dart(&text, at))?;
    Some(Typing {
        start: to_dart(&text, typed.start),
        query: typed.name.trim().to_string(),
        block: typed.form == LinkForm::Block,
    })
}

/// Writes a link over what is typed of it at the cursor: to `page`, or to
/// `block`, or with neither to a new page of the name typed.
#[flutter_rust_bridge::frb(sync)]
pub fn complete(
    text: String,
    at: u32,
    page: Option<String>,
    block: Option<String>,
) -> Option<Completed> {
    let at = from_dart(&text, at);
    let typed = lv_core::typed_link(&text, at)?;
    let (start, close) = (typed.start, typed.form.close());
    let link = if let Some(id) = block {
        block_ref_text(Uuid::parse_str(&id).ok()?)
    } else {
        let chosen = Suggest {
            typed,
            offers: Offers::Pages(page.into_iter().collect()),
            selected: 0,
            waiting: 0,
        };
        chosen.link()?
    };
    // Inside a link that was already closed: its end is replaced too.
    let closed = text[at..].starts_with(close);
    let end = if closed { at + close.len() } else { at };
    let text = format!("{}{link}{}", &text[..start], &text[end..]);
    Some(Completed {
        cursor: to_dart(&text, start + link.len()),
        text,
    })
}

/// A reference to a block, as it is written in a text.
#[flutter_rust_bridge::frb(sync)]
pub fn block_reference(id: String) -> Result<String, String> {
    Ok(block_ref_text(self::id(&id)?))
}

/// The id for a new block.
#[flutter_rust_bridge::frb(sync)]
pub fn new_block_id() -> String {
    lv_store::new_block_id().to_string()
}

/// An open database, in the graph used last.
#[flutter_rust_bridge::frb(opaque)]
pub struct Vault {
    db: Mutex<Db>,
    graph: i64,
}

impl Vault {
    /// Creates a new encrypted database. Never overwrites a file.
    pub fn create(path: String, password: String, graph: String) -> Result<Vault, String> {
        Self::with(Db::create(Path::new(&path), &password, &graph))
    }

    pub fn open(path: String, password: String) -> Result<Vault, String> {
        Self::with(Db::open(Path::new(&path), &password))
    }

    fn with(db: lv_store::Result<Db>) -> Result<Vault, String> {
        let db = db.map_err(|error| error.to_string())?;
        let graph = db.last_graph().map_err(|error| error.to_string())?.id;
        Ok(Vault {
            db: Mutex::new(db),
            graph,
        })
    }

    /// The pages written in or linked to last, the latest first.
    pub fn recent_pages(&self, limit: u32) -> Result<Vec<String>, String> {
        let pages = self.db()?.recent_pages(self.graph, limit as usize);
        pages.map_err(|error| error.to_string())
    }

    /// The page's name as stored, whatever the case it is asked for in.
    pub fn stored_name(&self, name: String) -> Result<String, String> {
        let page = self.db()?.load_page(self.graph, &name);
        page.map(|page| page.name)
            .map_err(|error| error.to_string())
    }

    /// The page's own blocks. A page that doesn't exist yet is empty.
    pub fn load_page(&self, name: String) -> Result<Vec<PageBlock>, String> {
        let page = self.db()?.load_page(self.graph, &name);
        let blocks = page.map_err(|error| error.to_string())?.blocks;
        Ok(blocks
            .into_iter()
            .map(|block| shown(block.uuid, block.depth, block.content))
            .collect())
    }

    /// The blocks on other pages that link to this one: the first `limit`.
    pub fn load_linked(&self, name: String, limit: u32) -> Result<Linked, String> {
        let page = self.db()?.load_page(self.graph, &name);
        let groups = page.map_err(|error| error.to_string())?.linked;
        let mut all: Vec<LinkedBlocks> = groups.into_iter().flat_map(linked).collect();
        let total = u32::try_from(all.len()).unwrap_or(u32::MAX);
        all.truncate(limit as usize);
        Ok(Linked { total, first: all })
    }

    /// A linked block, read again. `None` if it is gone.
    pub fn reload_linked(&self, block: String) -> Result<Option<LinkedBlocks>, String> {
        match self.db()?.load_block(self.graph, id(&block)?) {
            Ok(group) => Ok(linked(group).next()),
            Err(Error::NotFound) => Ok(None),
            Err(error) => Err(error.to_string()),
        }
    }

    /// Replaces the page's own blocks. Empty blocks at the end are left out,
    /// and a page without text and links to it is removed.
    pub fn save_page(&self, name: String, blocks: Vec<PageBlock>) -> Result<(), String> {
        let blocks = stored(blocks)?;
        let saved = self.db()?.save_page(self.graph, &name, &blocks, None);
        saved.map(|_| ()).map_err(|error| error.to_string())
    }

    /// Saves a linked block where it is. Gives its new roots, or `None` if it
    /// is gone from its page. Without text it is deleted.
    pub fn save_linked(
        &self,
        roots: Vec<i64>,
        blocks: Vec<PageBlock>,
    ) -> Result<Option<Vec<i64>>, String> {
        let blocks = stored(blocks)?;
        match self.db()?.save_subtree(self.graph, &roots, &blocks, None) {
            Ok((_, roots)) => Ok(Some(roots)),
            Err(Error::NotFound) => Ok(None),
            Err(error) => Err(error.to_string()),
        }
    }

    /// What references to these blocks show: the first line of each. One that
    /// is gone or empty is left out.
    pub fn targets(&self, ids: Vec<String>) -> Result<Vec<Target>, String> {
        let ids = ids
            .iter()
            .map(|text| id(text))
            .collect::<Result<Vec<_>, _>>()?;
        let texts = self.db()?.block_texts(self.graph, ids);
        let texts = texts.map_err(|error| error.to_string())?.into_iter();
        Ok(texts
            .map(|(id, text)| Target {
                id: id.to_string(),
                text: log_vault::links::first_line(&text).to_string(),
            })
            .filter(|target| !target.text.is_empty())
            .collect())
    }

    /// The page a block is on. `None` if the block is gone.
    pub fn page_of(&self, block: String) -> Result<Option<String>, String> {
        Ok(self.reload_linked(block)?.map(|found| found.source))
    }

    /// Up to `pages` page names and `texts` blocks for what was typed.
    pub fn search(&self, query: String, pages: u32, texts: u32) -> Result<Found, String> {
        let (query, pages, texts) = (query.trim(), pages as usize, texts as usize);
        let words: Vec<&str> = query.split_whitespace().collect();
        // One more than asked for, to know if there are more.
        let mut names = self.names(query, pages + 1)?;
        let hits = self
            .db()?
            .search_text(self.graph, &words, query, texts + 1)
            .map_err(|error| error.to_string())?;
        let more_pages = names.len() > pages;
        let more_texts = hits.len() > texts;
        names.truncate(pages);
        Ok(Found {
            pages: names
                .into_iter()
                .map(|(name, is_journal)| PageFound {
                    date: is_journal.then(|| date_in_words(&name)).flatten(),
                    name,
                })
                .collect(),
            more_pages,
            texts: found(hits, &words, texts),
            more_texts,
        })
    }

    /// Page names for a link that is being typed.
    pub fn suggest_pages(&self, query: String) -> Result<Vec<String>, String> {
        let names = self.names(&query, MAX_OFFERS)?;
        Ok(names.into_iter().map(|(name, _)| name).collect())
    }

    /// Blocks for a reference that is being typed in the block `inside`:
    /// never that block itself.
    pub fn suggest_blocks(&self, query: String, inside: String) -> Result<BlocksOffered, String> {
        let inside = id(&inside)?;
        let offers = self.db()?.offer_blocks(self.graph, &query, MAX_OFFERS + 1);
        let BlockOffers {
            mut blocks,
            only_hot,
        } = offers.map_err(|error| error.to_string())?;
        blocks.retain(|hit| hit.block != inside);
        Ok(BlocksOffered {
            blocks: found(blocks, &[], MAX_OFFERS),
            only_hot,
        })
    }

    /// Pages whose name holds the query, best first, then the written
    /// journals whose date matches it, newest first. Each with whether it is
    /// a journal.
    fn names(&self, query: &str, limit: usize) -> Result<Vec<(String, bool)>, String> {
        if query.is_empty() {
            return Ok(Vec::new());
        }
        let db = self.db()?;
        let pages = db.find_pages(self.graph, query, limit);
        let pages = pages.map_err(|error| error.to_string())?.into_iter();
        let mut names: Vec<(String, bool)> = pages.map(|name| (name, false)).collect();
        if names.len() < limit {
            let words: Vec<&str> = query.split_whitespace().collect();
            let journals = db.written_journals(self.graph);
            let journals = journals.map_err(|error| error.to_string())?.into_iter();
            let room = limit - names.len();
            let matching = journals.filter(|name| journal_matches(name, &words));
            names.extend(matching.take(room).map(|name| (name, true)));
        }
        Ok(names)
    }

    fn db(&self) -> Result<MutexGuard<'_, Db>, String> {
        self.db.lock().map_err(|error| error.to_string())
    }
}

fn id(text: &str) -> Result<Uuid, String> {
    Uuid::parse_str(text).map_err(|error| error.to_string())
}

fn shown(id: Uuid, depth: usize, text: String) -> PageBlock {
    PageBlock {
        id: id.to_string(),
        depth: u32::try_from(depth).unwrap_or(u32::MAX),
        text,
    }
}

/// The blocks to store. Empty blocks at the end are left out.
fn stored(blocks: Vec<PageBlock>) -> Result<Vec<Block>, String> {
    let used = blocks
        .iter()
        .rposition(|block| !block.text.trim().is_empty())
        .map_or(0, |last| last + 1);
    let blocks = blocks.into_iter().take(used).map(|block| {
        Ok(Block {
            id: Some(id(&block.id)?),
            depth: block.depth as usize,
            content: block.text,
        })
    });
    Ok(stored_form(&blocks.collect::<Result<Vec<_>, String>>()?))
}

fn linked(group: LinkedGroup) -> impl Iterator<Item = LinkedBlocks> {
    let source = group.source.name;
    group.refs.into_iter().map(move |found| LinkedBlocks {
        source: source.clone(),
        roots: vec![found.root],
        above: found
            .above
            .iter()
            .map(|(_, text)| log_vault::links::first_line(text).to_string())
            .collect(),
        blocks: found
            .blocks
            .into_iter()
            .filter_map(|block| Some(shown(block.id?, block.depth, block.content)))
            .collect(),
    })
}

/// The first `limit` of these blocks, with the places that match `words`.
fn found(hits: Vec<lv_store::TextHit>, words: &[&str], limit: usize) -> Vec<TextFound> {
    let hits = hits.into_iter().take(limit);
    hits.map(|hit| TextFound {
        marks: find_all(&hit.content, words)
            .into_iter()
            .flat_map(|range| [range.start, range.end])
            .map(|at| to_dart(&hit.content, at))
            .collect(),
        page: hit.page.name,
        block: hit.block.to_string(),
        text: hit.content,
    })
    .collect()
}
