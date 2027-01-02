//! Everything that touches the database. Runs on the worker thread: the UI
//! sends an [`Effect`], and gets exactly one [`Reply`] back, in order.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use lv_core::{Block, STATES, Uuid, block_refs, file_refs, is_journal_name, moved, name_key};
use lv_import::logseq::{file_name, link_files};
use lv_store::{
    BlockOffers, Db, Error, FileInfo, GraphInfo, Id, ImportOutcome, InUse, LinkedRef, NewFile,
    PageInfo, PageView,
};
use zeroize::Zeroizing;

use crate::links::{PREVIEW_ROWS, Targets};
use crate::search::{Found, journal_matches};
use crate::suggest::{MAX_OFFERS, Offers};

/// What was read of an export, ready to store.
pub struct Export {
    /// Name and blocks.
    pages: Vec<(String, Vec<Block>)>,
    /// The files that the blocks point at.
    files: Vec<NewFile>,
    /// How many pages had no name.
    skipped: usize,
    /// How many files the export links to that are not there.
    missing: usize,
}

/// The spinner's words while an import runs.
pub const IMPORTING: &str = "Importing…";

pub enum Effect {
    /// `import` is an export file and the name of the new graph it goes into.
    OpenDb {
        path: String,
        password: Zeroizing<String>,
        import: Option<(String, String)>,
    },
    /// `import` is an export file to fill the first graph with.
    CreateDb {
        path: String,
        password: Zeroizing<String>,
        graph: String,
        import: Option<String>,
    },
    /// Save the open page's own blocks.
    SavePage {
        page: String,
        blocks: Vec<Block>,
    },
    /// Save a linked reference back into its source block.
    SaveLinked {
        key: u64,
        blocks: Vec<Block>,
    },
    OpenPage {
        name: String,
        leave: String,
    },
    /// Open one block alone, in a block view.
    OpenBlock {
        block: Uuid,
        leave: String,
    },
    /// Open the page `by` rows down (or up) the pages list from the open one.
    StepPage {
        by: isize,
        leave: String,
    },
    /// The lists now show these rows. `pages_top` scrolls the pages list.
    View {
        view: View,
        pages_top: Option<usize>,
    },
    OpenGraph {
        id: Id,
        leave: String,
    },
    CreateGraph {
        name: String,
        leave: String,
    },
    RenameGraph {
        id: Id,
        name: String,
    },
    Rename {
        old: String,
        new: String,
        merge: bool,
    },
    /// Search the graph: up to `pages` page names and `text` blocks.
    /// `id` comes back with the answer, so an old answer can be told apart.
    Search {
        id: u64,
        query: String,
        pages: usize,
        text: usize,
    },
    /// Page names for a link that is being typed.
    Suggest {
        id: u64,
        query: String,
    },
    /// Blocks for a block reference that is being typed in the block `inside`.
    SuggestBlocks {
        id: u64,
        query: String,
        inside: Uuid,
    },
    /// Pages and blocks for a link with its own text that is being typed in
    /// the block `inside`. With nothing typed yet, the pages are `recent`.
    SuggestTargets {
        id: u64,
        query: String,
        inside: Uuid,
        recent: Vec<String>,
    },
    /// Files for the reference being typed.
    SuggestFiles {
        id: u64,
        query: String,
    },
    /// Every file of the graph, for the files list.
    Files,
    /// Delete a file for good.
    DeleteFile {
        id: Uuid,
    },
    Quit {
        leave: Option<String>,
    },
}

impl Effect {
    /// What the spinner says while this runs.
    #[must_use]
    pub fn label(&self) -> &'static str {
        match self {
            Self::OpenDb {
                import: Some(_), ..
            }
            | Self::CreateDb {
                import: Some(_), ..
            } => IMPORTING,
            Self::OpenDb { .. } => "Unlocking database…",
            Self::CreateDb { .. } => "Creating database…",
            Self::SavePage { .. } | Self::SaveLinked { .. } | Self::Quit { .. } => "Saving…",
            Self::OpenPage { .. } | Self::StepPage { .. } => "Opening page…",
            Self::OpenBlock { .. } => "Opening block…",
            // Too quick and too frequent to announce.
            Self::View { .. }
            | Self::Search { .. }
            | Self::Suggest { .. }
            | Self::SuggestBlocks { .. }
            | Self::SuggestTargets { .. }
            | Self::SuggestFiles { .. } => "",
            Self::OpenGraph { .. } => "Opening graph…",
            Self::CreateGraph { .. } => "Creating graph…",
            Self::Rename { .. } | Self::RenameGraph { .. } => "Renaming…",
            Self::Files => "Reading files…",
            Self::DeleteFile { .. } => "Deleting…",
        }
    }
}

/// A page as the editor shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageData {
    pub name: String,
    /// The stored pages under it in the hierarchy.
    pub children: Vec<String>,
    /// The page's own blocks.
    pub own: Vec<Block>,
    pub linked: Vec<LinkedData>,
    /// A block view: one block of the page `name` alone, as the only
    /// entry of `linked`. There is no own text then.
    pub block: bool,
    /// What the block references on it show.
    pub targets: Targets,
}

/// One linked reference: a block (with children) on another page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedData {
    /// Handle for saving this reference back; valid until the next page load.
    pub key: u64,
    pub source: String,
    /// The blocks above it on its page, outermost first. Shown, not edited.
    pub above: Vec<(Uuid, String)>,
    pub blocks: Vec<Block>,
}

/// The rows of the two lists that are on screen. Only these are loaded.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct View {
    /// Oldest and newest day shown in the journals list.
    pub from: String,
    pub to: String,
    /// Rows of the pages list.
    pub rows: usize,
}

/// What the lists need, for one [`View`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Lists {
    /// The days in view that have a stored journal, newest first.
    pub journals: Vec<String>,
    /// The page names in view, A→Z. The first is number `pages_top` of `pages_total`.
    pub pages: Vec<String>,
    pub pages_top: usize,
    pub pages_total: usize,
    /// How many blocks link to each task state, in the order of `STATES`.
    pub tasks: [usize; STATES.len()],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub graph: GraphInfo,
    pub graphs: Vec<GraphInfo>,
    pub lists: Lists,
    pub page: PageData,
    /// Something to tell the user once the graph is open.
    pub notice: Option<String>,
}

#[derive(Debug)]
pub enum Reply {
    /// A database or graph was opened (or couldn't be).
    Session(Result<Box<Session>, String>),
    /// A page was opened. `removed` is the page left behind, if it was empty.
    /// `notice` is something to tell the user about how it came to be open.
    Page {
        page: PageData,
        lists: Lists,
        removed: Option<PageInfo>,
        notice: Option<String>,
        /// The old and the new name, when a rename opened it.
        renamed: Option<(String, String)>,
    },
    Saved {
        created: Vec<String>,
        removed: Vec<PageInfo>,
        lists: Lists,
        /// What the block references on screen show now.
        targets: Targets,
    },
    /// Answer to [`Effect::View`].
    Lists(Lists),
    /// Answer to [`Effect::Search`].
    Found {
        id: u64,
        found: Found,
    },
    /// Answer to [`Effect::Suggest`], [`Effect::SuggestBlocks`],
    /// [`Effect::SuggestTargets`] and [`Effect::SuggestFiles`].
    Suggested {
        id: u64,
        offers: Offers,
    },
    /// Answer to [`Effect::RenameGraph`]: all graphs, with the new name.
    Graphs(Vec<GraphInfo>),
    /// Answer to [`Effect::Files`] and [`Effect::DeleteFile`]: every file that
    /// is there now, and the one that was deleted.
    Files {
        files: Vec<FileInfo>,
        deleted: Option<Uuid>,
    },
    /// Answer to [`Effect::StepPage`] when there is no page to step to.
    Stay,
    /// A rename would land on pages that exist. `question` says which.
    /// `alone` is set when the only one is the page `new` itself.
    NeedsMerge {
        old: String,
        new: String,
        question: String,
        alone: bool,
    },
    /// A box could not be saved: the linked reference `key`, or the open
    /// page's own text. Also the answer to every effect that would leave the
    /// page, until the box is saved.
    NotSaved {
        key: Option<u64>,
        message: String,
    },
    Error(String),
    Bye,
}

pub struct Backend {
    today: String,
    db: Option<Db>,
    /// Keeps others out while the database is open.
    in_use: Option<InUse>,
    graph: Id,
    /// The page open in the editor. It is never removed while open.
    open: String,
    /// The linked references on screen, by their key: the source blocks each
    /// one edits.
    bindings: HashMap<u64, Vec<Id>>,
    /// The blocks referred to on screen.
    referred: HashSet<Uuid>,
    /// The boxes whose last save failed, and why. The page is not left
    /// while there are any: their text is only on the screen.
    unsaved: HashMap<Option<u64>, String>,
    next_key: u64,
    view: View,
    pages_top: usize,
}

impl Backend {
    #[must_use]
    pub fn new(today: String) -> Self {
        Self {
            open: today.clone(),
            today,
            db: None,
            in_use: None,
            graph: 0,
            bindings: HashMap::new(),
            referred: HashSet::new(),
            unsaved: HashMap::new(),
            next_key: 0,
            view: View::default(),
            pages_top: 0,
        }
    }

    pub fn handle(&mut self, effect: Effect) -> Reply {
        let opening = matches!(
            effect,
            Effect::OpenDb { .. } | Effect::CreateDb { .. } | Effect::CreateGraph { .. }
        );
        let leaving = matches!(
            effect,
            Effect::OpenPage { .. }
                | Effect::OpenBlock { .. }
                | Effect::StepPage { .. }
                | Effect::OpenGraph { .. }
                | Effect::CreateGraph { .. }
                | Effect::Rename { .. }
        );
        if let Some((key, message)) = self.unsaved.iter().next().filter(|_| leaving) {
            return Reply::NotSaved {
                key: *key,
                message: message.clone(),
            };
        }
        let saving = match &effect {
            Effect::SavePage { .. } => Some(None),
            Effect::SaveLinked { key, .. } => Some(Some(*key)),
            _ => None,
        };
        let result = self.run(effect);
        if let Some(key) = saving {
            self.unsaved.remove(&key);
            // Not for a block that is gone: there is nowhere to save it.
            if let Err(error) = &result
                && !matches!(error, Error::NotFound)
            {
                let message = error.to_string();
                self.unsaved.insert(key, message.clone());
                return Reply::NotSaved { key, message };
            }
        }
        match result {
            Ok(reply) => reply,
            Err(error) if opening => Reply::Session(Err(error.to_string())),
            Err(error) => Reply::Error(error.to_string()),
        }
    }

    fn run(&mut self, effect: Effect) -> lv_store::Result<Reply> {
        match effect {
            Effect::OpenDb {
                path,
                password,
                import,
            } => self.open_db(&path, &password, import),
            Effect::CreateDb {
                path,
                password,
                graph,
                import,
            } => self.create_db(&path, &password, &graph, import.as_deref()),
            Effect::SavePage { page, blocks } => {
                let (graph, open) = (self.graph, self.open.clone());
                let out = self.db()?.save_page(graph, &page, &blocks, Some(&open))?;
                self.saved(out, &blocks)
            }
            Effect::SaveLinked { key, blocks } => {
                let (graph, open) = (self.graph, self.open.clone());
                let roots = self.bindings.get(&key).cloned().ok_or(Error::NotFound)?;
                let (out, roots) = self
                    .db()?
                    .save_subtree(graph, &roots, &blocks, Some(&open))?;
                self.bindings.insert(key, roots);
                self.saved(out, &blocks)
            }
            Effect::OpenPage { name, leave } => {
                let removed = self.leave(&leave, &name)?;
                Ok(Reply::Page {
                    page: self.page(&name)?,
                    lists: self.lists(true)?,
                    removed,
                    notice: None,
                    renamed: None,
                })
            }
            Effect::OpenBlock { block, leave } => self.open_block(block, &leave),
            Effect::StepPage { by, leave } => self.step_page(by, leave),
            Effect::View { view, pages_top } => {
                self.view = view;
                self.pages_top = pages_top.unwrap_or(self.pages_top);
                Ok(Reply::Lists(self.lists(false)?))
            }
            Effect::OpenGraph { id, leave } => {
                let graph = self.graph;
                self.db()?.leave_page(graph, &leave)?;
                self.db()?.set_last_graph(id)?;
                self.graph = id;
                self.session()
            }
            Effect::CreateGraph { name, leave } => {
                let created = self.db()?.create_graph(&name)?;
                self.run(Effect::OpenGraph {
                    id: created.id,
                    leave,
                })
            }
            Effect::RenameGraph { id, name } => {
                self.db()?.rename_graph(id, &name)?;
                Ok(Reply::Graphs(self.db()?.graphs()?))
            }
            Effect::Rename { old, new, merge } => self.rename_page(old, new, merge),
            Effect::Search {
                id,
                query,
                pages,
                text,
            } => self.search(id, &query, pages, text),
            Effect::Suggest { id, query } => {
                let names = self.find_names(&query, MAX_OFFERS)?;
                let offers = Offers::Pages(names.into_iter().map(|page| page.name).collect());
                Ok(Reply::Suggested { id, offers })
            }
            Effect::SuggestBlocks { id, query, inside } => {
                let offers = Offers::Blocks(self.find_blocks(&query, inside)?);
                Ok(Reply::Suggested { id, offers })
            }
            Effect::SuggestTargets {
                id,
                query,
                inside,
                recent,
            } => {
                let offers = self.find_targets(&query, inside, recent)?;
                Ok(Reply::Suggested { id, offers })
            }
            Effect::SuggestFiles { id, query } => self.find_files(id, &query),
            Effect::Files => self.files(None),
            Effect::DeleteFile { id } => self.files(Some(id)),
            Effect::Quit { leave } => {
                if let (Some(leave), Some(db)) = (leave, self.db.as_mut()) {
                    db.leave_page(self.graph, &leave)?;
                }
                Ok(Reply::Bye)
            }
        }
    }

    /// Files for the reference being typed.
    fn find_files(&mut self, id: u64, query: &str) -> lv_store::Result<Reply> {
        let graph = self.graph;
        let offers = Offers::Files(self.db()?.offer_files(graph, query, MAX_OFFERS)?);
        Ok(Reply::Suggested { id, offers })
    }

    /// Deletes the file `delete`, if there is one to delete, and gives the
    /// files that are there then.
    fn files(&mut self, delete: Option<Uuid>) -> lv_store::Result<Reply> {
        let graph = self.graph;
        let db = self.db()?;
        if let Some(id) = delete {
            db.delete_file(graph, id)?;
        }
        let files = db.files(graph)?;
        Ok(Reply::Files {
            files,
            deleted: delete,
        })
    }

    fn open_db(
        &mut self,
        path: &str,
        password: &str,
        import: Option<(String, String)>,
    ) -> lv_store::Result<Reply> {
        let path = expand(path);
        // Its own lock, from a try before this one.
        self.in_use = None;
        // Without a file there is nothing to lock, and `open` says so.
        let in_use = path.is_file().then(|| InUse::take(&path)).transpose()?;
        self.db = Some(Db::open(&path, password)?);
        self.in_use = in_use;
        self.graph = self.db()?.last_graph()?.id;
        let Some((file, name)) = import else {
            return self.session();
        };
        // A file that can't be imported: the database still opens, and says why.
        let export = match Export::read(&file) {
            Ok(export) => export,
            Err(message) => return self.session_saying(message),
        };
        match export.store(self.db()?, &name) {
            Ok(out) => self.imported(&out, &export),
            // Back to the form, to type another name.
            Err(error @ (lv_store::Error::NameTaken | lv_store::Error::EmptyName)) => {
                self.db = None;
                Err(error)
            }
            // Nothing of it was stored: the database opens as it was, and says why.
            Err(error) => self.session_saying(format!("Import failed: {error}")),
        }
    }

    fn create_db(
        &mut self,
        path: &str,
        password: &str,
        graph: &str,
        import: Option<&str>,
    ) -> lv_store::Result<Reply> {
        // Read the export first: if it can't be imported, no database is created.
        let read = match import.map(Export::read).transpose() {
            Ok(read) => read,
            Err(message) => return Ok(Reply::Session(Err(message))),
        };
        let path = expand(path);
        self.db = Some(Db::create(&path, password, graph)?);
        self.in_use = Some(InUse::take(&path)?);
        self.graph = self.db()?.last_graph()?.id;
        let Some(export) = read else {
            return self.session();
        };
        let graph = self.graph;
        match self.db()?.import_into(graph, &export.pages, &export.files) {
            Ok(out) => self.imported(&out, &export),
            Err(error) => self.session_saying(format!("Import failed: {error}")),
        }
    }

    fn search(
        &mut self,
        id: u64,
        query: &str,
        pages: usize,
        text: usize,
    ) -> lv_store::Result<Reply> {
        // One more than asked for is looked up, to know if there are more.
        let mut found = Found {
            pages: self.find_names(query, pages + 1)?,
            ..Found::default()
        };
        let words: Vec<&str> = query.split_whitespace().collect();
        let graph = self.graph;
        found.text = self.db()?.search_text(graph, &words, query, text + 1)?;
        found.more_pages = found.pages.len() > pages;
        found.more_text = found.text.len() > text;
        found.pages.truncate(pages);
        found.text.truncate(text);
        Ok(Reply::Found { id, found })
    }

    /// Up to `limit` pages whose name holds `query`, best first, then the
    /// written journals whose date matches its words, newest first.
    fn find_names(&mut self, query: &str, limit: usize) -> lv_store::Result<Vec<PageInfo>> {
        let graph = self.graph;
        let db = self.db()?;
        if query.is_empty() {
            return Ok(Vec::new());
        }
        let page = |name, is_journal| PageInfo { name, is_journal };
        let pages = db.find_pages(graph, query, limit)?;
        let mut found: Vec<PageInfo> = pages.into_iter().map(|name| page(name, false)).collect();
        if found.len() < limit {
            let words: Vec<&str> = query.split_whitespace().collect();
            let journals = db.written_journals(graph)?.into_iter();
            let room = limit - found.len();
            found.extend(
                journals
                    .filter(|name| journal_matches(name, &words))
                    .take(room)
                    .map(|name| page(name, true)),
            );
        }
        Ok(found)
    }

    /// The blocks to offer for the words of a reference that is being typed
    /// in the block `inside`: never that block itself.
    fn find_blocks(&mut self, query: &str, inside: Uuid) -> lv_store::Result<BlockOffers> {
        let graph = self.graph;
        // One more, as the block being typed in may be among them.
        let mut found = self.db()?.offer_blocks(graph, query, MAX_OFFERS + 1)?;
        found.blocks.retain(|hit| hit.block != inside);
        found.blocks.truncate(MAX_OFFERS);
        Ok(found)
    }

    /// The pages and blocks to offer for a link with its own text.
    fn find_targets(
        &mut self,
        query: &str,
        inside: Uuid,
        recent: Vec<String>,
    ) -> lv_store::Result<Offers> {
        let names = if query.is_empty() {
            recent
        } else {
            let found = self.find_names(query, MAX_OFFERS)?.into_iter();
            found.map(|page| page.name).collect()
        };
        Ok(Offers::targets(names, self.find_blocks(query, inside)?))
    }

    fn rename_page(&mut self, old: String, new: String, merge: bool) -> lv_store::Result<Reply> {
        let (graph, open) = (self.graph, self.open.clone());
        let renamed = match self
            .db()?
            .rename_page(graph, &old, &new, merge, Some(&open))
        {
            Err(Error::MergeNeeded { name, more }) => {
                let alone = more == 0 && name_key(&name) == name_key(&new);
                let question = Error::MergeNeeded { name, more }.to_string();
                return Ok(Reply::NeedsMerge {
                    old,
                    new,
                    question,
                    alone,
                });
            }
            result => result?.renamed,
        };
        // The open page may be the renamed one, or a page under it.
        let open = moved(&open, &old, &new).unwrap_or(open);
        Ok(Reply::Page {
            page: self.page(&open)?,
            lists: self.lists(true)?,
            removed: None,
            notice: renamed_notice(renamed),
            renamed: Some((old, new)),
        })
    }

    /// Opens the page `by` rows from the open one in the pages list.
    fn step_page(&mut self, by: isize, leave: String) -> lv_store::Result<Reply> {
        let (graph, open) = (self.graph, self.open.clone());
        let db = self.db()?;
        // Where the open page is in the list, or would be if it were stored.
        let at = db.pages_before(graph, Some(&open))?;
        let listed = db.page_names(graph, at, 1)?.first() == Some(&open);
        let to = at.saturating_add_signed(by - isize::from(!listed && by > 0));
        let last = db.pages_before(graph, None)?.saturating_sub(1);
        match db.page_names(graph, to.min(last), 1)?.pop() {
            Some(name) if name != open => self.run(Effect::OpenPage { name, leave }),
            _ => Ok(Reply::Stay),
        }
    }

    /// Leaves the page `from`, unless `to` is the same page. Returns it if
    /// it was empty and is removed.
    fn leave(&mut self, from: &str, to: &str) -> lv_store::Result<Option<PageInfo>> {
        if name_key(from) == name_key(to) {
            return Ok(None);
        }
        let graph = self.graph;
        self.db()?.leave_page(graph, from)
    }

    fn db(&mut self) -> lv_store::Result<&mut Db> {
        self.db.as_mut().ok_or(Error::NotFound)
    }

    /// Opens today's journal of the current graph.
    fn session(&mut self) -> lv_store::Result<Reply> {
        self.open = self.today.clone();
        let today = self.today.clone();
        let page = self.page(&today)?;
        let graph = self.graph;
        self.pages_top = 0;
        let lists = self.lists(true)?;
        let db = self.db()?;
        let graphs = db.graphs()?;
        let current = graphs
            .iter()
            .find(|g| g.id == graph)
            .cloned()
            .ok_or(Error::NotFound)?;
        Ok(Reply::Session(Ok(Box::new(Session {
            graph: current,
            graphs,
            lists,
            page,
            notice: None,
        }))))
    }

    /// Opens the graph an import filled, and says what was imported.
    fn imported(&mut self, out: &ImportOutcome, export: &Export) -> lv_store::Result<Reply> {
        self.db()?.set_last_graph(out.graph.id)?;
        self.graph = out.graph.id;
        self.session_saying(export.told(out))
    }

    /// [`Backend::session`], with a message for the status bar.
    fn session_saying(&mut self, notice: String) -> lv_store::Result<Reply> {
        let mut reply = self.session()?;
        if let Reply::Session(Ok(session)) = &mut reply {
            session.notice = Some(notice);
        }
        Ok(reply)
    }

    fn saved(&mut self, out: lv_store::Outcome, blocks: &[Block]) -> lv_store::Result<Reply> {
        self.refer(blocks.iter().map(|block| block.content.as_str()));
        Ok(Reply::Saved {
            created: out.created,
            removed: out.removed,
            lists: self.lists(false)?,
            targets: self.targets()?,
        })
    }

    /// Notes which blocks and files these texts, now on screen, refer to.
    fn refer<'a>(&mut self, texts: impl Iterator<Item = &'a str>) {
        for text in texts {
            let blocks = block_refs(text).into_iter().map(|found| found.id);
            let files = file_refs(text).into_iter().map(|found| found.id);
            self.referred.extend(blocks.chain(files));
        }
    }

    /// What the references on screen show: the start of each block, and the
    /// name of each file. An empty block shows nothing, so it counts as
    /// missing.
    fn targets(&mut self) -> lv_store::Result<Targets> {
        let (graph, ids) = (self.graph, self.referred.clone());
        let names = self.db()?.file_names(graph, ids.iter().copied())?;
        let mut texts = self.db()?.block_texts(graph, ids)?;
        texts.retain(|_, text| {
            let end = text.match_indices('\n').nth(PREVIEW_ROWS);
            text.truncate(end.map_or(text.len(), |(at, _)| at));
            !text.trim().is_empty()
        });
        texts.extend(names);
        Ok(texts)
    }

    /// Fills in the targets of a page that is about to be shown.
    fn with_targets(&mut self, mut page: PageData) -> lv_store::Result<PageData> {
        self.referred.clear();
        let linked = page.linked.iter();
        let above = linked.clone().flat_map(|l| &l.above).map(|(_, text)| text);
        let blocks = page.own.iter().chain(linked.flat_map(|l| &l.blocks));
        let texts = above.chain(blocks.map(|block| &block.content));
        self.refer(texts.map(String::as_str));
        page.targets = self.targets()?;
        Ok(page)
    }

    /// Loads the rows of the lists that are in view. `follow` first scrolls
    /// the pages list to the open page.
    fn lists(&mut self, follow: bool) -> lv_store::Result<Lists> {
        let (graph, view, open) = (self.graph, self.view.clone(), self.open.clone());
        let mut top = self.pages_top;
        let db = self.db()?;
        let total = db.pages_before(graph, None)?;
        if follow && !is_journal_name(&open) {
            let at = db.pages_before(graph, Some(&open))?;
            top = top.clamp((at + 1).saturating_sub(view.rows.max(1)), at);
        }
        top = top.min(total.saturating_sub(1));
        let mut tasks = [0; STATES.len()];
        for (count, state) in tasks.iter_mut().zip(STATES) {
            *count = db.count_refs(graph, state)?;
        }
        let lists = Lists {
            journals: db.journals_between(graph, &view.from, &view.to)?,
            pages: db.page_names(graph, top, view.rows)?,
            pages_top: top,
            pages_total: total,
            tasks,
        };
        self.pages_top = top;
        Ok(lists)
    }

    /// Loads the page to open, and hands out fresh keys for its linked
    /// references. The page is open under its stored name, whatever the case
    /// it was asked for in.
    fn page(&mut self, name: &str) -> lv_store::Result<PageData> {
        let graph = self.graph;
        let PageView {
            name,
            children,
            blocks,
            linked,
        } = self.db()?.load_page(graph, name)?;
        self.open.clone_from(&name);
        let own: Vec<Block> = blocks
            .into_iter()
            .map(|b| Block {
                id: Some(b.uuid),
                depth: b.depth,
                content: b.content,
            })
            .collect();
        self.bindings.clear();
        let mut data = PageData {
            name,
            children,
            own,
            linked: Vec::new(),
            block: false,
            targets: Targets::new(),
        };
        for group in linked {
            for reference in group.refs {
                let bound = self.bind(&group.source.name, reference);
                data.linked.push(bound);
            }
        }
        self.with_targets(data)
    }

    /// Hands out a fresh key for a linked reference, and remembers which
    /// block the key stands for.
    fn bind(&mut self, source: &str, reference: LinkedRef) -> LinkedData {
        self.next_key += 1;
        self.bindings.insert(self.next_key, vec![reference.root]);
        LinkedData {
            key: self.next_key,
            source: source.to_string(),
            above: reference.above,
            blocks: reference.blocks,
        }
    }

    /// Opens one block alone: the page it is on becomes the open page.
    fn open_block(&mut self, block: Uuid, leave: &str) -> lv_store::Result<Reply> {
        let graph = self.graph;
        let mut group = self.db()?.load_block(graph, block)?;
        let name = group.source.name;
        let removed = self.leave(leave, &name)?;
        self.open.clone_from(&name);
        self.bindings.clear();
        let linked = vec![self.bind(&name, group.refs.remove(0))];
        let page = self.with_targets(PageData {
            name,
            children: Vec::new(),
            own: Vec::new(),
            linked,
            block: true,
            targets: Targets::new(),
        })?;
        Ok(Reply::Page {
            page,
            lists: self.lists(true)?,
            removed,
            notice: None,
            renamed: None,
        })
    }
}

/// The text of an export file, or why it can't be read, in words for the user.
///
/// # Errors
/// The file is missing, unreadable, or not text.
pub fn read_export(path: &str) -> Result<String, String> {
    let bytes = std::fs::read(expand(path)).map_err(|error| {
        let reason = match error.kind() {
            std::io::ErrorKind::NotFound => "no such file".to_string(),
            std::io::ErrorKind::PermissionDenied => "permission denied".to_string(),
            _ => error.to_string(),
        };
        let mut message = format!("Can't read {path}: {reason}");
        if error.kind() == std::io::ErrorKind::PermissionDenied && cfg!(target_os = "macos") {
            message += ". macOS blocks terminal apps from Downloads, Desktop and Documents. \
                Move the file, or allow your terminal in System Settings → Privacy & Security \
                → Files and Folders.";
        }
        message
    })?;
    String::from_utf8(bytes).map_err(|_| format!("Can't read {path}: not a text file"))
}

impl Export {
    /// Reads an export file, and finds its files in the folder `assets`
    /// beside it. They are not read yet.
    ///
    /// # Errors
    /// Says why the file can't be read or converted.
    pub fn read(path: &str) -> Result<Self, String> {
        let mut imported =
            lv_import::logseq::read(&read_export(path)?).map_err(|e| e.to_string())?;
        let assets = expand(path).with_file_name("assets");
        // Each file once, however many blocks link to it.
        let mut ids: HashMap<String, Option<Uuid>> = HashMap::new();
        let mut files = Vec::new();
        link_files(&mut imported.pages, |asset| {
            let found = ids.entry(asset.to_string()).or_insert_with(|| {
                let path = assets.join(asset);
                // A folder, or a file that may not be read, is not there.
                let there = path.is_file() && std::fs::File::open(&path).is_ok();
                there.then(|| {
                    let file = NewFile::new(file_name(asset), path);
                    let id = file.id;
                    files.push(file);
                    id
                })
            });
            *found
        });
        let pages = imported.pages.into_iter();
        Ok(Self {
            pages: pages.map(|page| (page.name, page.blocks)).collect(),
            files,
            skipped: imported.skipped,
            missing: ids.values().filter(|id| id.is_none()).count(),
        })
    }

    /// Stores it in a new graph.
    ///
    /// # Errors
    /// Those of [`Db::import_graph`].
    pub fn store(&self, db: &mut Db, graph: &str) -> lv_store::Result<ImportOutcome> {
        db.import_graph(graph, &self.pages, &self.files)
    }

    /// Says what was imported.
    #[must_use]
    pub fn told(&self, out: &ImportOutcome) -> String {
        let some = |count: usize, what: &str, then: &str| match count {
            0 => String::new(),
            n => format!(", {}{then}", counted(n, what)),
        };
        format!(
            "Imported {}, {}{} into \"{}\"{}{}",
            counted(out.pages, "page"),
            counted(out.blocks, "block"),
            some(out.files, "file", ""),
            out.graph.name,
            some(self.skipped, "page", " skipped (no name)"),
            some(self.missing, "file", " not found"),
        )
    }
}

/// Says how many pages a rename changed, if it was more than the one.
#[must_use]
pub fn renamed_notice(renamed: usize) -> Option<String> {
    (renamed > 1).then(|| format!("Renamed {renamed} pages"))
}

/// The name offered for the graph an export file goes into: the file's name without `.edn`.
#[must_use]
pub fn graph_name(path: &str) -> String {
    let stem = Path::new(path)
        .file_stem()
        .map(|stem| stem.to_string_lossy());
    match stem.as_deref().map(str::trim) {
        Some(stem) if !stem.is_empty() => stem.to_string(),
        _ => "Imported".to_string(),
    }
}

/// `1 page`, `4,210 pages`.
fn counted(count: usize, what: &str) -> String {
    let digits = count.to_string();
    let mut number = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            number.push(',');
        }
        number.push(digit);
    }
    format!("{number} {what}{}", if count == 1 { "" } else { "s" })
}

/// Expands a leading `~/` to the home folder.
fn expand(path: &str) -> PathBuf {
    match (path.strip_prefix("~/"), std::env::var_os("HOME")) {
        (Some(rest), Some(home)) => PathBuf::from(home).join(rest),
        _ => PathBuf::from(path),
    }
}
