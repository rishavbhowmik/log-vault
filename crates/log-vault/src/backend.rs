//! Everything that touches the database. Runs on the worker thread: the UI
//! sends an [`Effect`], and gets exactly one [`Reply`] back, in order.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use lv_core::{Block, is_journal_name, parse, render};
use lv_store::{Db, Error, GraphInfo, Id, PageInfo, PageView};
use zeroize::Zeroizing;

use crate::config::{Change, Config};

/// The spinner's words while an import runs.
pub const IMPORTING: &str = "Importing…";

pub enum Effect {
    OpenDb {
        path: String,
        password: Zeroizing<String>,
    },
    CreateDb {
        path: String,
        password: Zeroizing<String>,
        graph: String,
    },
    /// Save the open page's own blocks.
    SavePage {
        page: String,
        text: String,
    },
    /// Save a linked reference back into its source block.
    SaveLinked {
        key: u64,
        text: String,
    },
    OpenPage {
        name: String,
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
    Rename {
        old: String,
        new: String,
        merge: bool,
    },
    /// Import an export file into a new graph, and open that graph.
    Import {
        path: String,
        leave: String,
    },
    /// Write one changed setting into the config file.
    SetConfig(Change),
    Quit {
        leave: Option<String>,
    },
}

impl Effect {
    /// What the spinner says while this runs.
    #[must_use]
    pub fn label(&self) -> &'static str {
        match self {
            Self::OpenDb { .. } => "Unlocking database…",
            Self::CreateDb { .. } => "Creating database…",
            Self::SavePage { .. } | Self::SaveLinked { .. } | Self::Quit { .. } => "Saving…",
            Self::OpenPage { .. } | Self::StepPage { .. } => "Opening page…",
            // Too quick and too frequent to announce.
            Self::View { .. } | Self::SetConfig(_) => "",
            Self::OpenGraph { .. } => "Opening graph…",
            Self::CreateGraph { .. } => "Creating graph…",
            Self::Rename { .. } => "Renaming…",
            Self::Import { .. } => IMPORTING,
        }
    }
}

/// A page as the editor shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageData {
    pub name: String,
    /// The page's own blocks, as text.
    pub own: String,
    pub linked: Vec<LinkedData>,
}

/// One linked reference: a block (with children) on another page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedData {
    /// Handle for saving this reference back; valid until the next page load.
    pub key: u64,
    pub source: String,
    pub text: String,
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
    /// The newest stored journal of the graph.
    pub latest_journal: Option<String>,
    /// The page names in view, A→Z. The first is number `pages_top` of `pages_total`.
    pub pages: Vec<String>,
    pub pages_top: usize,
    pub pages_total: usize,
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
    Page {
        page: PageData,
        lists: Lists,
        removed: Option<PageInfo>,
    },
    Saved {
        created: Vec<String>,
        removed: Vec<PageInfo>,
        lists: Lists,
    },
    /// Answer to [`Effect::View`].
    Lists(Lists),
    /// Answer to [`Effect::StepPage`] when there is no page to step to.
    Stay,
    /// Done, with nothing to show.
    Done,
    NeedsMerge {
        old: String,
        new: String,
    },
    Error(String),
    Bye,
}

pub struct Backend {
    today: String,
    db: Option<Db>,
    graph: Id,
    /// The page open in the editor. It is never removed while open.
    open: String,
    /// For each linked reference on screen: the source blocks it edits.
    bindings: HashMap<u64, Vec<Id>>,
    next_key: u64,
    view: View,
    pages_top: usize,
    /// The config file the options screen writes to.
    pub config_path: Option<PathBuf>,
}

impl Backend {
    #[must_use]
    pub fn new(today: String) -> Self {
        Self {
            open: today.clone(),
            today,
            db: None,
            graph: 0,
            bindings: HashMap::new(),
            next_key: 0,
            view: View::default(),
            pages_top: 0,
            config_path: None,
        }
    }

    pub fn handle(&mut self, effect: Effect) -> Reply {
        let opening = matches!(
            effect,
            Effect::OpenDb { .. } | Effect::CreateDb { .. } | Effect::CreateGraph { .. }
        );
        match self.run(effect) {
            Ok(reply) => reply,
            Err(error) if opening => Reply::Session(Err(error.to_string())),
            Err(error) => Reply::Error(error.to_string()),
        }
    }

    fn run(&mut self, effect: Effect) -> lv_store::Result<Reply> {
        match effect {
            Effect::OpenDb { path, password } => {
                self.db = Some(Db::open(&expand(&path), &password)?);
                self.graph = self.db()?.last_graph()?.id;
                self.session()
            }
            Effect::CreateDb {
                path,
                password,
                graph,
            } => {
                self.db = Some(Db::create(&expand(&path), &password, &graph)?);
                self.graph = self.db()?.last_graph()?.id;
                self.session()
            }
            Effect::SavePage { page, text } => {
                let (graph, open) = (self.graph, self.open.clone());
                let out = self
                    .db()?
                    .save_page(graph, &page, &parse(&text), Some(&open))?;
                self.saved(out)
            }
            Effect::SaveLinked { key, text } => {
                let (graph, open) = (self.graph, self.open.clone());
                let roots = self.bindings.get(&key).cloned().ok_or(Error::NotFound)?;
                let (out, roots) =
                    self.db()?
                        .save_subtree(graph, &roots, &parse(&text), Some(&open))?;
                self.bindings.insert(key, roots);
                self.saved(out)
            }
            Effect::OpenPage { name, leave } => {
                let graph = self.graph;
                self.open.clone_from(&name);
                let removed = if leave == name {
                    None
                } else {
                    self.db()?.leave_page(graph, &leave)?
                };
                Ok(Reply::Page {
                    page: self.page(&name)?,
                    lists: self.lists(true)?,
                    removed,
                })
            }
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
            Effect::Rename { old, new, merge } => {
                let (graph, open) = (self.graph, self.open.clone());
                match self
                    .db()?
                    .rename_page(graph, &old, &new, merge, Some(&open))
                {
                    Err(Error::MergeNeeded(_)) => return Ok(Reply::NeedsMerge { old, new }),
                    result => result?,
                };
                if open == old {
                    self.open = new;
                }
                let open = self.open.clone();
                Ok(Reply::Page {
                    page: self.page(&open)?,
                    lists: self.lists(true)?,
                    removed: None,
                })
            }
            Effect::Import { path, leave } => self.import(&path, &leave),
            Effect::SetConfig(change) => {
                let written = match &self.config_path {
                    Some(path) => Config::write(path, &change),
                    None => Err("Can't find where config.toml goes".into()),
                };
                Ok(written.map_or_else(Reply::Error, |()| Reply::Done))
            }
            Effect::Quit { leave } => {
                if let (Some(leave), Some(db)) = (leave, self.db.as_mut()) {
                    db.leave_page(self.graph, &leave)?;
                }
                Ok(Reply::Bye)
            }
        }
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

    /// Reads an export file into a new graph and opens it. On any error
    /// nothing is written and the open graph stays open.
    fn import(&mut self, path: &str, leave: &str) -> lv_store::Result<Reply> {
        let imported = match read_export(path)
            .and_then(|text| lv_import::logseq::read(&text).map_err(|error| error.to_string()))
        {
            Ok(imported) => imported,
            Err(message) => return Ok(Reply::Error(message)),
        };
        let pages: Vec<(String, Vec<Block>)> = imported
            .pages
            .into_iter()
            .map(|page| (page.name, page.blocks))
            .collect();
        let graph = self.graph;
        let db = self.db()?;
        let out = db.import_graph(&graph_name(path), &pages)?;
        db.leave_page(graph, leave)?;
        db.set_last_graph(out.graph.id)?;
        self.graph = out.graph.id;

        let skipped = match imported.skipped {
            0 => String::new(),
            n => format!(", {} skipped (no name)", counted(n, "page")),
        };
        let notice = format!(
            "Imported {}, {} into \"{}\"{skipped}",
            counted(out.pages, "page"),
            counted(out.blocks, "block"),
            out.graph.name
        );
        let mut reply = self.session()?;
        if let Reply::Session(Ok(session)) = &mut reply {
            session.notice = Some(notice);
        }
        Ok(reply)
    }

    fn saved(&mut self, out: lv_store::Outcome) -> lv_store::Result<Reply> {
        Ok(Reply::Saved {
            created: out.created,
            removed: out.removed,
            lists: self.lists(false)?,
        })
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
        let lists = Lists {
            journals: db.journals_between(graph, &view.from, &view.to)?,
            latest_journal: db.latest_journal(graph)?,
            pages: db.page_names(graph, top, view.rows)?,
            pages_top: top,
            pages_total: total,
        };
        self.pages_top = top;
        Ok(lists)
    }

    /// Loads a page and hands out fresh keys for its linked references.
    fn page(&mut self, name: &str) -> lv_store::Result<PageData> {
        let graph = self.graph;
        let PageView {
            name,
            blocks,
            linked,
        } = self.db()?.load_page(graph, name)?;
        let own: Vec<Block> = blocks
            .into_iter()
            .map(|b| Block {
                depth: b.depth,
                content: b.content,
            })
            .collect();
        self.bindings.clear();
        let mut data = PageData {
            name,
            own: render(&own),
            linked: Vec::new(),
        };
        for group in linked {
            for reference in group.refs {
                self.next_key += 1;
                self.bindings.insert(self.next_key, vec![reference.root]);
                data.linked.push(LinkedData {
                    key: self.next_key,
                    source: group.source.name.clone(),
                    text: render(&reference.blocks),
                });
            }
        }
        Ok(data)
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

/// The graph an export file is imported into: the file's name without `.edn`.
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
        if i > 0 && (digits.len() - i) % 3 == 0 {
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
