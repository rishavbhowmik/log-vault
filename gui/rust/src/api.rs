//! What Dart can call.
#![forbid(unsafe_code)]

use std::ops::Range;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use log_vault::backend::{Export, graph_name, renamed_notice};
use log_vault::config::{Change, Config, Setting};
use log_vault::desktop::{copy_web, open_web};
use log_vault::outline::{self, Row};
use log_vault::search::{date_in_words, find_all, journal_matches};
use log_vault::suggest::{MAX_OFFERS, Offers, Suggest};
use lv_core::{
    Block, LinkForm, STATES, Uuid, block_ref_text, block_refs, file_ref_text, file_refs,
    is_journal_name, ref_spans, state_index, state_of, web_links,
};
use lv_store::{BlockOffers, Db, Error, InUse, LinkedGroup};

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
    /// The blocks above it, outermost first: their ids and first lines.
    /// Shown, not edited.
    pub above: Vec<Target>,
    pub blocks: Vec<PageBlock>,
}

/// A page under the open one.
pub struct PageUnder {
    /// 0 is right under it.
    pub depth: u32,
    pub name: String,
}

/// What is shown below the blocks of a page: the pages under it, the first of
/// the blocks that link to it, and how many of those there are.
pub struct Linked {
    pub under: Vec<PageUnder>,
    pub total: u32,
    pub first: Vec<LinkedBlocks>,
}

#[derive(Clone, Copy)]
pub enum LinkKind {
    Page,
    Block,
    File,
    Web,
}

/// A link in a text. Places in a text are counted as Dart counts them.
pub struct LinkSpan {
    pub start: u32,
    pub end: u32,
    pub kind: LinkKind,
    /// The name of a page, the id of a block or a file, or a web address.
    pub target: String,
    /// The text of its own, if it has one: `[text]((…))`.
    pub label: Option<String>,
}

/// A stored file, without its contents.
pub struct StoredFile {
    pub id: String,
    pub name: String,
    /// In bytes.
    pub size: i64,
    /// When it was added, in seconds since 1970.
    pub added: i64,
    /// How many blocks point at it.
    pub blocks: u32,
    /// Its size, its day and its number of blocks, to show beside the name.
    pub about: String,
}

/// What a reference to a block or a file shows.
pub struct Target {
    pub id: String,
    pub text: String,
}

/// The link being typed at the cursor.
pub struct Typing {
    pub start: u32,
    pub query: String,
    pub kind: LinkKind,
    /// After a text, `[text]((`: a page or a block. The kind is block.
    pub labelled: bool,
}

/// A text after a suggestion was written into it.
pub struct Completed {
    pub text: String,
    pub cursor: u32,
}

/// A task state, which is a page.
pub struct TaskState {
    pub name: String,
    pub blocks: u32,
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
    /// The files in the block, with their names.
    pub files: Vec<Target>,
}

pub struct Found {
    pub pages: Vec<PageFound>,
    pub more_pages: bool,
    pub files: Vec<StoredFile>,
    pub more_files: bool,
    pub texts: Vec<TextFound>,
    pub more_texts: bool,
}

pub struct BlocksOffered {
    /// Before the blocks: only for a link with its own text.
    pub pages: Vec<String>,
    pub blocks: Vec<TextFound>,
    /// Only the hottest blocks were looked at.
    pub only_hot: bool,
}

pub struct Graph {
    pub id: i64,
    pub name: String,
}

/// What a rename did.
pub struct Renamed {
    /// Nothing yet: pages with the new names exist. Asks whether to merge.
    pub question: Option<String>,
    /// How many pages it was, if more than one.
    pub notice: Option<String>,
}

/// The graph an import made, and what came in.
pub struct ImportedGraph {
    pub graph: i64,
    pub notice: String,
}

/// The settings of the window.
pub struct Options {
    /// Task tracking: the tasks on the right, and the task key.
    pub tasks: bool,
    /// A click on a link shows the links of its block, to open one.
    pub click_asks: bool,
    /// The colour of the app, as `#RRGGBB`. `None` is its own.
    pub accent: Option<String>,
    /// Why the file is not used.
    pub warning: Option<String>,
}

/// The blocks after a change to their tree, and where the cursor goes.
pub struct Changed {
    pub blocks: Vec<PageBlock>,
    pub row: u32,
    pub at: u32,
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

/// The links to pages, blocks and files in a block's text, in order.
#[flutter_rust_bridge::frb(sync)]
pub fn links(text: String) -> Vec<LinkSpan> {
    let span = |range: Range<usize>, label: Option<Range<usize>>, kind, target| LinkSpan {
        start: to_dart(&text, range.start),
        end: to_dart(&text, range.end),
        kind,
        target,
        label: label.map(|at| text[at].to_string()),
    };
    let pages = ref_spans(&text).into_iter();
    let blocks = block_refs(&text).into_iter();
    let files = file_refs(&text).into_iter();
    let web = web_links(&text).into_iter();
    let mut links: Vec<LinkSpan> = pages
        .map(|found| span(found.range, found.label, LinkKind::Page, found.name))
        .chain(blocks.map(|b| span(b.range, b.label, LinkKind::Block, b.id.to_string())))
        .chain(files.map(|f| span(f.range, f.label, LinkKind::File, f.id.to_string())))
        .chain(web.map(|at| span(at.clone(), None, LinkKind::Web, text[at].to_string())))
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
        labelled: matches!(typed.form, LinkForm::Labelled),
        kind: match typed.form {
            LinkForm::Block | LinkForm::Labelled => LinkKind::Block,
            LinkForm::File => LinkKind::File,
            _ => LinkKind::Page,
        },
    })
}

/// Writes a link over what is typed of it at the cursor: to `page`, or to
/// `block` or `file`, or with none of them to a new page of the name typed.
#[flutter_rust_bridge::frb(sync)]
pub fn complete(
    text: String,
    at: u32,
    page: Option<String>,
    block: Option<String>,
    file: Option<String>,
) -> Option<Completed> {
    let at = from_dart(&text, at);
    let typed = lv_core::typed_link(&text, at)?;
    let (start, close) = (typed.start, typed.form.close());
    let link = if let Some(id) = block {
        block_ref_text(Uuid::parse_str(&id).ok()?)
    } else if let Some(id) = file {
        file_ref_text(Uuid::parse_str(&id).ok()?)
    } else {
        let pages = page.into_iter().collect();
        let offers = match typed.form {
            LinkForm::Labelled => Offers::targets(pages, BlockOffers::default()),
            _ => Offers::Pages(pages),
        };
        let chosen = Suggest {
            typed,
            offers,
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

/// The link `link`, which is one whole link, with another text of its own, or
/// without one. `None` if there is no such link.
#[flutter_rust_bridge::frb(sync)]
pub fn with_label(link: String, label: String) -> Option<String> {
    lv_core::with_label(&link, &label)
}

/// `Enter` at `at`: breaks the block in two, or puts a new one above or
/// below. An empty nested block goes one level up.
#[flutter_rust_bridge::frb(sync)]
pub fn enter(blocks: Vec<PageBlock>, row: u32, at: u32) -> Option<Changed> {
    change(blocks, row, |rows, row| {
        let at = from_dart(&rows[row].text, at);
        Some(outline::enter(rows, row, at))
    })
}

/// A new block right below the one at `row`.
#[flutter_rust_bridge::frb(sync)]
pub fn open_below(blocks: Vec<PageBlock>, row: u32) -> Option<Changed> {
    change(blocks, row, |rows, row| {
        Some((outline::open_below(rows, row), 0))
    })
}

/// Joins a block to the one above. Its children are kept.
#[flutter_rust_bridge::frb(sync)]
pub fn join_up(blocks: Vec<PageBlock>, row: u32) -> Option<Changed> {
    change(blocks, row, |rows, row| {
        Some((row.checked_sub(1)?, outline::join_up(rows, row)?))
    })
}

/// Moves a block and those under it one level deeper, or back. `None` if it
/// can't move.
#[flutter_rust_bridge::frb(sync)]
pub fn move_block(blocks: Vec<PageBlock>, row: u32, deeper: bool) -> Option<Changed> {
    change(blocks, row, |rows, row| {
        let moved = if deeper {
            outline::indent(rows, row)
        } else {
            outline::outdent(rows, row)
        };
        moved.then_some((row, 0))
    })
}

/// A space typed right after a `-` that starts a line, at `at`: a new block.
/// `None` if the `-` is not one, and the space is only a space.
#[flutter_rust_bridge::frb(sync)]
pub fn typed_marker(blocks: Vec<PageBlock>, row: u32, at: u32) -> Option<Changed> {
    change(blocks, row, |rows, row| {
        let text = &rows[row].text;
        let at = from_dart(text, at);
        let line = outline::text_line(text, at).start;
        (text[line..at].trim_start() == "-").then(|| outline::marker(rows, row, at))
    })
}

/// The text of a block in its next task state, and where the cursor goes.
#[flutter_rust_bridge::frb(sync)]
pub fn next_task(mut text: String, at: u32) -> Completed {
    let at = from_dart(&text, at);
    let at = outline::next_task(&mut text, at);
    Completed {
        cursor: to_dart(&text, at),
        text,
    }
}

/// Whether a block is a finished task.
#[flutter_rust_bridge::frb(sync)]
pub fn is_done(text: String) -> bool {
    state_of(&text) == Some("DONE")
}

/// What to say when there is nothing to undo, because the page was changed
/// from another place.
#[flutter_rust_bridge::frb(sync)]
pub fn nothing_to_undo() -> String {
    log_vault::editor::STALE.to_string()
}

/// What to say for the task key while task tracking is off.
#[flutter_rust_bridge::frb(sync)]
pub fn tasks_off() -> String {
    log_vault::editor::TASKS_OFF.to_string()
}

/// Whether a page can get another name: not a journal, and not a task state.
#[flutter_rust_bridge::frb(sync)]
pub fn can_rename(name: String) -> bool {
    !is_journal_name(&name) && state_index(&name).is_none()
}

/// The name a page has after `old` was renamed to `new`: the page itself, or
/// one under it. `None` if it keeps its name.
#[flutter_rust_bridge::frb(sync)]
pub fn moved(name: String, old: String, new: String) -> Option<String> {
    lv_core::moved(&name, &old, &new)
}

/// The pages a page is under, the outermost first.
#[flutter_rust_bridge::frb(sync)]
pub fn pages_above(name: String) -> Vec<String> {
    let above = std::iter::successors(lv_core::parent(&name), |name| lv_core::parent(name));
    let mut above: Vec<String> = above.map(str::to_string).collect();
    above.reverse();
    above
}

/// The name offered for the graph an export file goes into.
#[flutter_rust_bridge::frb(sync)]
pub fn graph_name_for(path: String) -> String {
    graph_name(&path)
}

/// The settings file: `gui.toml`, beside the terminal app's `config.toml`
/// and written in the same way.
fn options_file() -> Option<std::path::PathBuf> {
    Some(Config::path()?.with_file_name("gui.toml"))
}

/// The messages are about the terminal app's file.
fn about_options(problem: &str) -> String {
    problem.replace("config.toml", "gui.toml")
}

/// The settings. Those of the app itself if there is no file, or if it has a
/// mistake.
#[flutter_rust_bridge::frb(sync)]
pub fn read_options() -> Options {
    let (config, warning) = options_file().map_or_else(
        || (Config::default(), None),
        |path| Config::load_from(&path),
    );
    Options {
        tasks: config.tasks,
        click_asks: config.left_click_asks,
        accent: Some(config.accent.to_string()).filter(|accent| accent.starts_with('#')),
        warning: warning.as_deref().map(about_options),
    }
}

fn write_option(table: &'static str, key: &'static str, value: Setting) -> Result<(), String> {
    let path = options_file().ok_or("Can't find your home folder")?;
    let change = Change { table, key, value };
    Config::write(&path, &change).map_err(|problem| about_options(&problem))
}

pub fn write_tasks(on: bool) -> Result<(), String> {
    write_option("tasks", "enabled", Setting::Bool(on))
}

pub fn write_click_asks(on: bool) -> Result<(), String> {
    write_option("mouse", "left_click_asks", Setting::Bool(on))
}

/// `accent` is `#RRGGBB`.
pub fn write_accent(accent: String) -> Result<(), String> {
    write_option("theme", "accent", Setting::Text(accent))
}

/// Opens a web address in the browser.
pub fn open_address(address: String) -> Result<(), String> {
    open_web(&address).map_err(|problem| format!("Can't open the browser: {problem}"))
}

/// Copies a web address to the system's clipboard. Nothing else may go there.
pub fn copy_address(address: String) -> Result<(), String> {
    copy_web(&address).map_err(|problem| format!("Can't copy the address: {problem}"))
}

/// The database both apps use. Makes its folder if needed.
#[flutter_rust_bridge::frb(sync)]
pub fn default_database() -> Result<String, String> {
    let path = Config::default_database().ok_or("Can't find your home folder")?;
    if let Some(folder) = path.parent() {
        Config::create_private_folder(folder).map_err(|error| error.to_string())?;
    }
    Ok(path.to_string_lossy().into_owned())
}

/// Pastes text at the cursor. Its `- ` lines become blocks.
#[flutter_rust_bridge::frb(sync)]
pub fn paste(blocks: Vec<PageBlock>, row: u32, at: u32, text: String) -> Option<Changed> {
    change(blocks, row, |rows, row| {
        let at = from_dart(&rows[row].text, at);
        Some(outline::paste(rows, row, at, &text))
    })
}

/// The row after a block and all those under it.
#[flutter_rust_bridge::frb(sync)]
pub fn subtree_end(depths: Vec<u32>, row: u32) -> u32 {
    let rows: Vec<Row> = depths
        .into_iter()
        .map(|depth| Row {
            id: Uuid::nil(),
            depth: depth as usize,
            text: String::new(),
        })
        .collect();
    u32::try_from(outline::subtree_end(&rows, row as usize)).unwrap_or(u32::MAX)
}

/// Applies one of the outline's edits, which give the cursor's new place.
fn change(
    blocks: Vec<PageBlock>,
    row: u32,
    edit: impl FnOnce(&mut Vec<Row>, usize) -> Option<(usize, usize)>,
) -> Option<Changed> {
    let rows = blocks.into_iter().map(|block| {
        Some(Row {
            id: id(&block.id).ok()?,
            depth: block.depth as usize,
            text: block.text,
        })
    });
    let mut rows: Vec<Row> = rows.collect::<Option<_>>()?;
    let row = row as usize;
    if row >= rows.len() {
        return None;
    }
    let (row, at) = edit(&mut rows, row)?;
    Some(Changed {
        at: to_dart(&rows[row].text, at),
        row: u32::try_from(row).ok()?,
        blocks: rows
            .into_iter()
            .map(|row| shown(row.id, row.depth, row.text))
            .collect(),
    })
}

/// A reference to a block, as it is written in a text.
#[flutter_rust_bridge::frb(sync)]
pub fn block_reference(id: String) -> Result<String, String> {
    Ok(block_ref_text(self::id(&id)?))
}

/// A reference to a file, as it is written in a text.
#[flutter_rust_bridge::frb(sync)]
pub fn file_reference(id: String) -> Result<String, String> {
    Ok(file_ref_text(self::id(&id)?))
}

/// The id for a new block.
#[flutter_rust_bridge::frb(sync)]
pub fn new_block_id() -> String {
    lv_store::new_block_id().to_string()
}

/// An open database, in one of its graphs.
#[flutter_rust_bridge::frb(opaque)]
pub struct Vault {
    file: Arc<OpenFile>,
    graph: i64,
}

struct OpenFile {
    db: Mutex<Db>,
    /// Keeps other apps out. After `db`: let go once that is closed.
    _in_use: InUse,
}

impl Vault {
    /// Creates a new encrypted database. Never overwrites a file.
    pub fn create(path: String, password: String, graph: String) -> Result<Vault, String> {
        let path = Path::new(&path);
        let db = Db::create(path, &password, &graph);
        Self::with(db, InUse::take(path))
    }

    pub fn open(path: String, password: String) -> Result<Vault, String> {
        let path = Path::new(&path);
        let in_use = InUse::take(path).map_err(|error| error.to_string())?;
        Self::with(Db::open(path, &password), Ok(in_use))
    }

    fn with(db: lv_store::Result<Db>, in_use: lv_store::Result<InUse>) -> Result<Vault, String> {
        let db = db.map_err(|error| error.to_string())?;
        let graph = db.last_graph().map_err(|error| error.to_string())?.id;
        let file = OpenFile {
            db: Mutex::new(db),
            _in_use: in_use.map_err(|error| error.to_string())?,
        };
        Ok(Vault {
            file: Arc::new(file),
            graph,
        })
    }

    /// Every graph, A→Z.
    pub fn graphs(&self) -> Result<Vec<Graph>, String> {
        let graphs = self.db()?.graphs().map_err(|error| error.to_string())?;
        let graphs = graphs.into_iter().map(|graph| Graph {
            id: graph.id,
            name: graph.name,
        });
        Ok(graphs.collect())
    }

    /// The graph this one is in.
    #[flutter_rust_bridge::frb(sync)]
    pub fn graph(&self) -> i64 {
        self.graph
    }

    /// The same database in another graph, which is now the one used last.
    pub fn open_graph(&self, id: i64) -> Result<Vault, String> {
        let set = self.db()?.set_last_graph(id);
        set.map_err(|error| error.to_string())?;
        Ok(Vault {
            file: Arc::clone(&self.file),
            graph: id,
        })
    }

    /// Makes an empty graph. Gives its id.
    pub fn create_graph(&self, name: String) -> Result<i64, String> {
        let graph = self.db()?.create_graph(&name);
        graph
            .map(|graph| graph.id)
            .map_err(|error| error.to_string())
    }

    /// Gives this graph another name.
    pub fn rename_graph(&self, name: String) -> Result<(), String> {
        let renamed = self.db()?.rename_graph(self.graph, &name);
        renamed.map_err(|error| error.to_string())
    }

    /// Reads an export of Logseq into a new graph: all of it, or nothing.
    pub fn import_logseq(&self, path: String, graph: String) -> Result<ImportedGraph, String> {
        let export = Export::read(&path)?;
        let out = export.store(&mut *self.db()?, &graph);
        let out = out.map_err(|error| match error {
            Error::NameTaken | Error::EmptyName => error.to_string(),
            error => format!("Import failed: {error}"),
        })?;
        Ok(ImportedGraph {
            graph: out.graph.id,
            notice: export.told(&out),
        })
    }

    /// Renames a page and the pages under it, with every link to them. If
    /// pages with the new names exist it only asks, unless `merge` is set.
    pub fn rename_page(&self, old: String, new: String, merge: bool) -> Result<Renamed, String> {
        let new = new.trim();
        if new == old {
            return Err(log_vault::editor::CURRENT_NAME.to_string());
        }
        let renamed = self
            .db()?
            .rename_page(self.graph, &old, new, merge, Some(&old));
        match renamed {
            Ok(out) => Ok(Renamed {
                question: None,
                notice: renamed_notice(out.renamed),
            }),
            Err(error @ Error::MergeNeeded { .. }) => Ok(Renamed {
                question: Some(error.to_string()),
                notice: None,
            }),
            Err(error) => Err(error.to_string()),
        }
    }

    /// The pages written in or linked to last, the latest first.
    pub fn recent_pages(&self, limit: u32) -> Result<Vec<String>, String> {
        let pages = self.db()?.recent_pages(self.graph, limit as usize);
        pages.map_err(|error| error.to_string())
    }

    /// Each task state, in their order, with how many blocks link to it.
    pub fn tasks(&self) -> Result<Vec<TaskState>, String> {
        let db = self.db()?;
        let states = STATES.iter().map(|state| {
            let count = db.count_refs(self.graph, state);
            Ok(TaskState {
                name: (*state).to_string(),
                blocks: u32::try_from(count.map_err(|error| error.to_string())?)
                    .unwrap_or(u32::MAX),
            })
        });
        states.collect()
    }

    /// How many pages there are that are not journals.
    pub fn page_count(&self) -> Result<u32, String> {
        let count = self.db()?.pages_before(self.graph, None);
        let count = count.map_err(|error| error.to_string())?;
        Ok(u32::try_from(count).unwrap_or(u32::MAX))
    }

    /// `rows` names of those pages, A→Z, from position `top` on.
    pub fn page_names(&self, top: u32, rows: u32) -> Result<Vec<String>, String> {
        let names = self
            .db()?
            .page_names(self.graph, top as usize, rows as usize);
        names.map_err(|error| error.to_string())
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
        let page = page.map_err(|error| error.to_string())?;
        let under = lv_core::tree(&page.name, &page.children).into_iter();
        let under = under.map(|(depth, name)| PageUnder {
            depth: u32::try_from(depth).unwrap_or(u32::MAX),
            name,
        });
        let mut all: Vec<LinkedBlocks> = page.linked.into_iter().flat_map(linked).collect();
        let total = u32::try_from(all.len()).unwrap_or(u32::MAX);
        all.truncate(limit as usize);
        for one in &mut all {
            self.name_above(one)?;
        }
        Ok(Linked {
            under: under.collect(),
            total,
            first: all,
        })
    }

    /// A linked block, read again. `None` if it is gone.
    pub fn reload_linked(&self, block: String) -> Result<Option<LinkedBlocks>, String> {
        let group = match self.db()?.load_block(self.graph, id(&block)?) {
            Ok(group) => group,
            Err(Error::NotFound) => return Ok(None),
            Err(error) => return Err(error.to_string()),
        };
        let mut found = linked(group).next();
        if let Some(one) = &mut found {
            self.name_above(one)?;
        }
        Ok(found)
    }

    /// The dim lines above a linked block are as they are read.
    fn name_above(&self, linked: &mut LinkedBlocks) -> Result<(), String> {
        let db = self.db()?;
        for line in &mut linked.above {
            let read = db.text_to_read(self.graph, std::mem::take(&mut line.text));
            line.text = read.map_err(|error| error.to_string())?;
        }
        Ok(())
    }

    /// Stores a file, and gives its id. Texts can be saved meanwhile.
    pub fn add_file(&self, path: String, name: String) -> Result<String, String> {
        let added = lv_store::add_file(&self.file.db, self.graph, &name, Path::new(&path));
        added
            .map(|id| id.to_string())
            .map_err(|error| error.to_string())
    }

    /// Stores contents that are only in memory as a file, and gives its id.
    pub fn add_contents(&self, contents: Vec<u8>, name: String) -> Result<String, String> {
        let added = lv_store::add_contents(&self.file.db, self.graph, &name, &contents);
        added
            .map(|id| id.to_string())
            .map_err(|error| error.to_string())
    }

    /// Every file, the one added last first.
    pub fn files(&self) -> Result<Vec<StoredFile>, String> {
        let files = self.db()?.files(self.graph);
        let files = files.map_err(|error| error.to_string())?.into_iter();
        Ok(files.map(listed).collect())
    }

    /// The stored file with the same contents as the one at `path`, if any.
    pub fn same_file(&self, path: String) -> Result<Option<StoredFile>, String> {
        let same = lv_store::same_file(&self.file.db, self.graph, Path::new(&path));
        same.map(|file| file.map(listed))
            .map_err(|error| error.to_string())
    }

    /// The contents of a file, in memory. `None` if it has more than `most`
    /// bytes.
    pub fn file_contents(&self, id: String, most: i64) -> Result<Option<Vec<u8>>, String> {
        let id = self::id(&id)?;
        let files = self.db()?.files(self.graph);
        let files = files.map_err(|error| error.to_string())?;
        if files.iter().any(|file| file.id == id && file.size > most) {
            return Ok(None);
        }
        let read = lv_store::read_file(&self.file.db, self.graph, id);
        read.map(Some).map_err(|error| error.to_string())
    }

    /// The small picture of a file. `None`: none was made yet. Empty: none
    /// can be made.
    pub fn thumbnail(&self, id: String) -> Result<Option<Vec<u8>>, String> {
        let kept = self.db()?.thumbnail(self.graph, self::id(&id)?);
        kept.map_err(|error| error.to_string())
    }

    /// Keeps the small picture of a file. Empty if none can be made.
    pub fn keep_thumbnail(&self, id: String, picture: Vec<u8>) -> Result<(), String> {
        let mut db = self.db()?;
        let kept = db.set_thumbnail(self.graph, self::id(&id)?, &picture);
        kept.map_err(|error| error.to_string())
    }

    /// Deletes a file for good. The blocks that point at it stay.
    pub fn delete_file(&self, id: String) -> Result<(), String> {
        let gone = self.db()?.delete_file(self.graph, self::id(&id)?);
        gone.map_err(|error| error.to_string())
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

    /// What references to these blocks and files show: the first line of the
    /// block, or the name of the file. One that is gone or empty is left out.
    pub fn targets(&self, ids: Vec<String>) -> Result<Vec<Target>, String> {
        let ids = ids
            .iter()
            .map(|text| id(text))
            .collect::<Result<Vec<_>, _>>()?;
        let db = self.db()?;
        let names = db.file_names(self.graph, ids.iter().copied());
        let names = names.map_err(|error| error.to_string())?;
        let texts = db.block_texts(self.graph, ids);
        let texts = texts.map_err(|error| error.to_string())?.into_iter();
        Ok(texts
            .chain(names)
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

    /// Up to `pages` page names, `files` files and `texts` blocks for what was
    /// typed.
    pub fn search(
        &self,
        query: String,
        pages: u32,
        files: u32,
        texts: u32,
    ) -> Result<Found, String> {
        let (query, pages) = (query.trim(), pages as usize);
        let (files, texts) = (files as usize, texts as usize);
        let words: Vec<&str> = query.split_whitespace().collect();
        // One more than asked for, to know if there are more.
        let mut names = self.names(query, pages + 1)?;
        let hits = self
            .db()?
            .search_text(self.graph, &words, query, texts + 1)
            .map_err(|error| error.to_string())?;
        let mut stored = self
            .db()?
            .offer_files(self.graph, query, files + 1)
            .map_err(|error| error.to_string())?;
        let more_files = stored.len() > files;
        stored.truncate(files);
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
            files: stored.into_iter().map(listed).collect(),
            more_files,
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
        let BlockOffers { blocks, only_hot } = self.blocks_for(&query, &inside)?;
        Ok(BlocksOffered {
            pages: Vec::new(),
            blocks: found(blocks, &[], MAX_OFFERS),
            only_hot,
        })
    }

    /// Pages and blocks for a link with its own text. With nothing typed yet,
    /// the pages are `recent`.
    pub fn suggest_targets(
        &self,
        query: String,
        inside: String,
        recent: Vec<String>,
    ) -> Result<BlocksOffered, String> {
        let pages = if query.is_empty() {
            recent
        } else {
            self.suggest_pages(query.clone())?
        };
        let offers = Offers::targets(pages, self.blocks_for(&query, &inside)?);
        let Offers::Targets(pages, BlockOffers { blocks, only_hot }) = offers else {
            return Err("No targets".into());
        };
        Ok(BlocksOffered {
            pages,
            blocks: found(blocks, &[], MAX_OFFERS),
            only_hot,
        })
    }

    fn blocks_for(&self, query: &str, inside: &str) -> Result<BlockOffers, String> {
        let inside = id(inside)?;
        let offers = self.db()?.offer_blocks(self.graph, query, MAX_OFFERS + 1);
        let mut offers = offers.map_err(|error| error.to_string())?;
        offers.blocks.retain(|hit| hit.block != inside);
        offers.blocks.truncate(MAX_OFFERS);
        Ok(offers)
    }

    /// Files for a reference that is being typed.
    pub fn suggest_files(&self, query: String) -> Result<Vec<StoredFile>, String> {
        let files = self.db()?.offer_files(self.graph, &query, MAX_OFFERS);
        let files = files.map_err(|error| error.to_string())?;
        Ok(files.into_iter().map(listed).collect())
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
        self.file.db.lock().map_err(|error| error.to_string())
    }
}

fn listed(file: lv_store::FileInfo) -> StoredFile {
    StoredFile {
        about: log_vault::files::about(&file),
        id: file.id.to_string(),
        name: file.name,
        size: file.size,
        added: file.added,
        blocks: u32::try_from(file.blocks).unwrap_or(u32::MAX),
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
    let rows = blocks.into_iter().map(|block| {
        Ok(Row {
            id: id(&block.id)?,
            depth: block.depth as usize,
            text: block.text,
        })
    });
    let rows = rows.collect::<Result<Vec<_>, String>>()?;
    Ok(outline::blocks_from_rows(&rows))
}

fn linked(group: LinkedGroup) -> impl Iterator<Item = LinkedBlocks> {
    let source = group.source.name;
    group.refs.into_iter().map(move |found| LinkedBlocks {
        source: source.clone(),
        roots: vec![found.root],
        above: found
            .above
            .iter()
            .map(|(id, text)| Target {
                id: id.to_string(),
                text: log_vault::links::first_line(text).to_string(),
            })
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
        files: hit
            .files
            .into_iter()
            .map(|(id, text)| Target {
                id: id.to_string(),
                text,
            })
            .collect(),
    })
    .collect()
}
