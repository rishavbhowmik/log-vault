//! Persistence: one `SQLCipher`-encrypted `SQLite` file. See docs/concepts.md.
//!
//! Blocks are rows. Every write is one transaction that also keeps the
//! reference index (`block_ref`) and page lifetimes correct.

mod file;
mod integrity;
mod lock;
mod search;
mod write;

use std::collections::{HashMap, HashSet};
use std::path::Path;

use lv_core::{Block, Uuid, is_under, name_key};
use rusqlite::{Connection, OptionalExtension, params};

pub use file::{FileInfo, NewFile, add_contents, add_file, read_file, same_file};
pub use lock::InUse;
pub use search::{BlockOffers, MIN_SEARCH_CHARS, TextHit};

/// The number of a row, used inside the database only. A block also has an
/// id of its own, a [`Uuid`]: that is what the app and `((id))` know it by.
pub type Id = i64;

/// A random id for a new block. The only place that makes one.
#[must_use]
pub fn new_block_id() -> Uuid {
    Uuid::new_v4()
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Wrong password, or not a log-vault database")]
    Unlock,
    #[error("This database is already open in another log-vault")]
    InUse,
    #[error("A file already exists at that location")]
    Exists,
    #[error("That folder doesn't exist")]
    NoFolder,
    #[error("That name is already used")]
    NameTaken,
    #[error("Enter a name")]
    EmptyName,
    #[error("Names can't hold [[ or ]], or start with [ or end with ]")]
    InvalidName,
    #[error("Journals can't be renamed")]
    JournalRename,
    #[error("A task state can't be renamed")]
    StateRename,
    #[error("A page can't be renamed to a date")]
    DateName,
    #[error("Pages under it can't keep that name")]
    ChildNames,
    /// A rename would land on pages that exist: the first one, and how many more.
    #[error("{}", merge_question(.name, *.more))]
    MergeNeeded { name: String, more: usize },
    #[error("This database was made by an older log-vault. Create a new one and import again.")]
    OldDatabase,
    #[error("That no longer exists")]
    NotFound,
    #[error("Only files can be added, not folders")]
    NotAFile,
    #[error("That graph already has pages")]
    NotEmpty,
    #[error("Database error: {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("File error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

fn merge_question(name: &str, more: usize) -> String {
    if more == 0 {
        format!("\"{name}\" already exists")
    } else {
        format!("\"{name}\" and {more} more already exist")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphInfo {
    pub id: Id,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageInfo {
    pub name: String,
    pub is_journal: bool,
}

/// A stored block, in document order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredBlock {
    pub id: Id,
    pub uuid: Uuid,
    pub parent: Option<Id>,
    pub position: i64,
    pub depth: usize,
    pub content: String,
}

/// A block elsewhere in the graph that references the viewed page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedRef {
    /// The referencing block.
    pub root: Id,
    /// The blocks above it, outermost first: its parent last. Each with its id.
    pub above: Vec<(Uuid, String)>,
    /// That block and its children, depths relative to the root.
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedGroup {
    pub source: PageInfo,
    pub refs: Vec<LinkedRef>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageView {
    /// The page's name as stored, whatever the case it was asked for in.
    pub name: String,
    /// The stored pages under it in the hierarchy, A→Z.
    pub children: Vec<String>,
    pub blocks: Vec<StoredBlock>,
    pub linked: Vec<LinkedGroup>,
}

/// What a write changed.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub inserted: usize,
    pub updated: usize,
    pub deleted: usize,
    /// Pages that came into existence because a block now references them.
    pub created: Vec<String>,
    /// Pages removed because they have no content and no references.
    pub removed: Vec<PageInfo>,
    /// Pages a rename gave another name, or merged into another page.
    pub renamed: usize,
}

/// What an import stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportOutcome {
    /// The new graph.
    pub graph: GraphInfo,
    /// Pages in it, including those that exist only because they are referenced.
    pub pages: usize,
    pub blocks: usize,
    pub files: usize,
}

pub struct Db {
    conn: Connection,
}

/// The shape of the tables, and what counts as a link in the reference
/// index. A database with another number is refused.
const SCHEMA_VERSION: &str = "9";

const SCHEMA: &str = "
CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE graph (
    id   INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE
);
CREATE TABLE page (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    graph_id   INTEGER NOT NULL REFERENCES graph(id),
    name       TEXT NOT NULL,
    name_key   TEXT NOT NULL,
    is_journal INTEGER NOT NULL,
    UNIQUE (graph_id, name_key)
);
CREATE TABLE block (
    id        INTEGER PRIMARY KEY AUTOINCREMENT,
    uuid      BLOB NOT NULL,
    page_id   INTEGER NOT NULL REFERENCES page(id) DEFERRABLE INITIALLY DEFERRED,
    parent_id INTEGER REFERENCES block(id) DEFERRABLE INITIALLY DEFERRED,
    position  INTEGER NOT NULL,
    content   TEXT NOT NULL,
    edited    INTEGER
);
CREATE INDEX block_uuid ON block(uuid);
CREATE INDEX block_edited ON block(edited) WHERE edited IS NOT NULL;
CREATE INDEX block_page ON block(page_id);
CREATE INDEX block_parent ON block(parent_id);
CREATE TABLE block_ref (
    block_id INTEGER NOT NULL REFERENCES block(id) ON DELETE CASCADE,
    page_id  INTEGER NOT NULL REFERENCES page(id) DEFERRABLE INITIALLY DEFERRED,
    PRIMARY KEY (block_id, page_id)
) WITHOUT ROWID;
CREATE INDEX block_ref_page ON block_ref(page_id);
CREATE TABLE block_link (
    block_id INTEGER NOT NULL REFERENCES block(id) ON DELETE CASCADE,
    target   BLOB NOT NULL,
    PRIMARY KEY (block_id, target)
) WITHOUT ROWID;
CREATE INDEX block_link_target ON block_link(target);
CREATE TABLE file (
    id       INTEGER PRIMARY KEY AUTOINCREMENT,
    uuid     BLOB NOT NULL,
    graph_id INTEGER NOT NULL REFERENCES graph(id),
    name     TEXT NOT NULL,
    size     INTEGER NOT NULL,
    added    INTEGER NOT NULL,
    md5      BLOB,
    -- A small picture of the file. NULL: none was made yet. Empty: none can
    -- be made. Last, so that reading the others never reads it.
    thumbnail BLOB
);
CREATE INDEX file_uuid ON file(uuid);
CREATE TABLE file_part (
    id       INTEGER PRIMARY KEY AUTOINCREMENT,
    file_id  INTEGER NOT NULL REFERENCES file(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    data     BLOB NOT NULL,
    UNIQUE (file_id, position)
);
CREATE TABLE block_file (
    block_id  INTEGER NOT NULL REFERENCES block(id) ON DELETE CASCADE,
    file_uuid BLOB NOT NULL,
    PRIMARY KEY (block_id, file_uuid)
) WITHOUT ROWID;
CREATE INDEX block_file_uuid ON block_file(file_uuid);
INSERT INTO meta VALUES ('app', 'log-vault');
";

/// The search index: an FTS5 table over the text of every block, inside
/// the encrypted file. It holds no text of its own (`content=`), and
/// triggers keep it in step with `block` in the same transaction as every
/// write. `trigram` finds any part of a word, in any language, whatever the
/// case; its price is that it needs 3 characters to search.
const SEARCH_INDEX: &str = "
CREATE VIRTUAL TABLE block_text USING fts5(
    content, content='block', content_rowid='id', tokenize='trigram'
);
CREATE TRIGGER block_text_insert AFTER INSERT ON block BEGIN
    INSERT INTO block_text (rowid, content) VALUES (new.id, new.content);
END;
CREATE TRIGGER block_text_delete AFTER DELETE ON block BEGIN
    INSERT INTO block_text (block_text, rowid, content) VALUES ('delete', old.id, old.content);
END;
CREATE TRIGGER block_text_update AFTER UPDATE OF content ON block BEGIN
    INSERT INTO block_text (block_text, rowid, content) VALUES ('delete', old.id, old.content);
    INSERT INTO block_text (rowid, content) VALUES (new.id, new.content);
END;
";

impl Db {
    /// Creates a new encrypted database with its first graph.
    ///
    /// # Errors
    /// `Exists` (never overwrites), `NoFolder`, `EmptyName`, or a database error.
    pub fn create(path: &Path, password: &str, first_graph: &str) -> Result<Self> {
        let first_graph = trimmed_graph_name(first_graph)?;
        if path.exists() {
            return Err(Error::Exists);
        }
        let folder = path.parent().filter(|p| !p.as_os_str().is_empty());
        if folder.is_some_and(|p| !p.is_dir()) {
            return Err(Error::NoFolder);
        }
        // `create_new` fails if the file appeared meanwhile, and lets us
        // restrict permissions before anything is written.
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        }
        drop(file);

        let mut db = Self {
            conn: Self::connect(path, password)?,
        };
        // Only possible before the first table is made.
        db.conn.pragma_update(None, "auto_vacuum", "INCREMENTAL")?;
        let tx = db.conn.transaction()?;
        tx.execute_batch(SCHEMA)?;
        tx.execute_batch(SEARCH_INDEX)?;
        tx.execute("INSERT INTO meta VALUES ('schema', ?1)", [SCHEMA_VERSION])?;
        tx.execute("INSERT INTO graph (name) VALUES (?1)", [first_graph])?;
        tx.execute(
            "INSERT INTO meta VALUES ('last_graph', ?1)",
            [tx.last_insert_rowid()],
        )?;
        tx.commit()?;
        Ok(db)
    }

    /// Opens an existing database.
    ///
    /// # Errors
    /// `Unlock` for a wrong password or a file that isn't a log-vault database.
    /// `OldDatabase` for one with another schema number.
    pub fn open(path: &Path, password: &str) -> Result<Self> {
        if !path.is_file() {
            return Err(Error::Unlock);
        }
        let conn = Self::connect(path, password)?;
        let app: Option<String> = conn
            .query_row("SELECT value FROM meta WHERE key = 'app'", [], |r| r.get(0))
            .optional()
            .map_err(|_| Error::Unlock)?;
        if app.as_deref() != Some("log-vault") {
            return Err(Error::Unlock);
        }
        let schema: Option<String> = conn
            .query_row("SELECT value FROM meta WHERE key = 'schema'", [], |r| {
                r.get(0)
            })
            .optional()?;
        if schema.as_deref() != Some(SCHEMA_VERSION) {
            return Err(Error::OldDatabase);
        }
        // They are in no list. Next time is early enough if it fails.
        file::remove_unfinished(&conn).ok();
        Ok(Self { conn })
    }

    fn connect(path: &Path, password: &str) -> Result<Connection> {
        let conn = Connection::open(path)?;
        // The key must be the first statement on the connection.
        conn.pragma_update(None, "key", password)?;
        conn.pragma_update(None, "cipher_memory_security", "ON")?;
        conn.pragma_update(None, "temp_store", "MEMORY")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        // The first real read fails if the key is wrong.
        conn.query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()))
            .map_err(|_| Error::Unlock)?;
        Ok(conn)
    }

    /// All graphs, A→Z.
    ///
    /// # Errors
    /// Database errors.
    pub fn graphs(&self) -> Result<Vec<GraphInfo>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name FROM graph ORDER BY name")?;
        let rows = stmt.query_map([], |r| {
            Ok(GraphInfo {
                id: r.get(0)?,
                name: r.get(1)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// # Errors
    /// `EmptyName` if empty, `NameTaken` if used.
    pub fn create_graph(&mut self, name: &str) -> Result<GraphInfo> {
        let name = graph_name(&self.conn, name, None)?;
        self.conn
            .execute("INSERT INTO graph (name) VALUES (?1)", [name])?;
        Ok(GraphInfo {
            id: self.conn.last_insert_rowid(),
            name: name.to_string(),
        })
    }

    /// Gives a graph another name. Its pages are not touched.
    ///
    /// # Errors
    /// `EmptyName` if empty, `NameTaken` if another graph has it, `NotFound` if no such graph.
    pub fn rename_graph(&mut self, id: Id, name: &str) -> Result<()> {
        let name = graph_name(&self.conn, name, Some(id))?;
        let changed = self.conn.execute(
            "UPDATE graph SET name = ?1 WHERE id = ?2",
            params![name, id],
        )?;
        if changed == 0 {
            return Err(Error::NotFound);
        }
        Ok(())
    }

    /// The graph to open on start: the last one used.
    ///
    /// # Errors
    /// Database errors.
    pub fn last_graph(&self) -> Result<GraphInfo> {
        let graph = self.conn.query_row(
            "SELECT id, name FROM graph
             ORDER BY id = (SELECT CAST(value AS INTEGER) FROM meta WHERE key = 'last_graph') DESC, id
             LIMIT 1",
            [],
            |r| Ok(GraphInfo { id: r.get(0)?, name: r.get(1)? }),
        )?;
        Ok(graph)
    }

    /// # Errors
    /// Database errors.
    pub fn set_last_graph(&mut self, graph: Id) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO meta VALUES ('last_graph', ?1)",
            [graph],
        )?;
        Ok(())
    }

    /// Every page of the graph, A→Z.
    ///
    /// # Errors
    /// Database errors.
    pub fn pages(&self, graph: Id) -> Result<Vec<PageInfo>> {
        let mut stmt = self
            .conn
            .prepare("SELECT name, is_journal FROM page WHERE graph_id = ?1 ORDER BY name_key")?;
        let rows = stmt.query_map([graph], |r| {
            Ok(PageInfo {
                name: r.get(0)?,
                is_journal: r.get(1)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Stored journals dated `from..=to`, newest first. For a list that
    /// shows a window of days, so it never loads them all.
    ///
    /// # Errors
    /// Database errors.
    pub fn journals_between(&self, graph: Id, from: &str, to: &str) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT name FROM page WHERE graph_id = ?1 AND is_journal
             AND name_key BETWEEN ?2 AND ?3 ORDER BY name_key DESC",
        )?;
        let rows = stmt.query_map((graph, from, to), |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// `rows` names of non-journal pages, A→Z whatever the case, starting at
    /// position `top`.
    ///
    /// # Errors
    /// Database errors.
    pub fn page_names(&self, graph: Id, top: usize, rows: usize) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT name FROM page WHERE graph_id = ?1 AND NOT is_journal
             ORDER BY name_key LIMIT ?2 OFFSET ?3",
        )?;
        let (rows, top) = (
            i64::try_from(rows).unwrap_or(0),
            i64::try_from(top).unwrap_or(0),
        );
        let names = stmt.query_map((graph, rows, top), |r| r.get(0))?;
        Ok(names.collect::<rusqlite::Result<_>>()?)
    }

    /// How many non-journal pages sort before `name`: its position in the
    /// A→Z list. With no name, how many there are.
    ///
    /// # Errors
    /// Database errors.
    pub fn pages_before(&self, graph: Id, name: Option<&str>) -> Result<usize> {
        let count: i64 = self.conn.query_row(
            "SELECT count(*) FROM page WHERE graph_id = ?1 AND NOT is_journal
             AND (?2 IS NULL OR name_key < ?2)",
            (graph, name.map(name_key)),
            |r| r.get(0),
        )?;
        Ok(usize::try_from(count).unwrap_or(0))
    }

    /// How many blocks of the graph link to the page `name`.
    ///
    /// # Errors
    /// Database errors.
    pub fn count_refs(&self, graph: Id, name: &str) -> Result<usize> {
        let count: i64 = self.conn.query_row(
            "SELECT count(*) FROM block_ref r JOIN page p ON p.id = r.page_id
             WHERE p.graph_id = ?1 AND p.name_key = ?2",
            (graph, name_key(name)),
            |r| r.get(0),
        )?;
        Ok(usize::try_from(count).unwrap_or(0))
    }

    /// A page's own blocks plus its linked references, and the pages under
    /// it. A page that doesn't exist yet (e.g. today's empty journal) loads
    /// as empty, under the name it was asked for.
    ///
    /// # Errors
    /// Database errors.
    pub fn load_page(&self, graph: Id, name: &str) -> Result<PageView> {
        let children = children(&self.conn, graph, name)?
            .into_iter()
            .map(|(_, name)| name)
            .collect();
        let Some((page, stored)) = page_named(&self.conn, graph, name)? else {
            return Ok(PageView {
                name: name.to_string(),
                children,
                blocks: Vec::new(),
                linked: Vec::new(),
            });
        };
        Ok(PageView {
            name: stored,
            children,
            blocks: load_blocks(&self.conn, page)?,
            linked: self.linked_refs(page)?,
        })
    }

    /// One block alone, as a linked reference shows it: the blocks above it,
    /// and it with everything under it.
    ///
    /// # Errors
    /// `NotFound` if there is no such block in `graph`.
    pub fn load_block(&self, graph: Id, block: Uuid) -> Result<LinkedGroup> {
        let id = block_id(&self.conn, graph, block)?.ok_or(Error::NotFound)?;
        let page = block_page(&self.conn, graph, id)?;
        let source = self.conn.query_row(
            "SELECT name, is_journal FROM page WHERE id = ?1",
            [page],
            |r| {
                Ok(PageInfo {
                    name: r.get(0)?,
                    is_journal: r.get(1)?,
                })
            },
        )?;
        let blocks = load_blocks(&self.conn, page)?;
        let at = blocks.iter().position(|b| b.id == id);
        let at = at.ok_or(Error::NotFound)?;
        let mut path = Vec::new();
        for (i, block) in blocks[..at].iter().enumerate() {
            path.truncate(block.depth);
            path.push(i);
        }
        path.truncate(blocks[at].depth);
        let refs = vec![reference(&blocks, at, &path)];
        Ok(LinkedGroup { source, refs })
    }

    /// The texts of the blocks with these ids, to show (see
    /// [`Db::text_to_read`]). An id without a block in `graph` is left out.
    ///
    /// # Errors
    /// Database errors.
    pub fn block_texts(
        &self,
        graph: Id,
        ids: impl IntoIterator<Item = Uuid>,
    ) -> Result<HashMap<Uuid, String>> {
        let mut stmt = self
            .conn
            .prepare_cached("SELECT content FROM block WHERE id = ?1")?;
        let mut texts = HashMap::new();
        for uuid in ids {
            if let Some(id) = block_id(&self.conn, graph, uuid)? {
                let text = stmt.query_row([id], |r| r.get(0))?;
                texts.insert(uuid, self.text_to_read(graph, text)?);
            }
        }
        Ok(texts)
    }

    /// Blocks on other pages that reference `page`, top-most only, grouped by
    /// source page: journals newest first, then pages A→Z.
    fn linked_refs(&self, page: Id) -> Result<Vec<LinkedGroup>> {
        let mut stmt = self.conn.prepare(
            "SELECT b.id, b.page_id, p.name, p.is_journal
             FROM block_ref r
             JOIN block b ON b.id = r.block_id
             JOIN page p ON p.id = b.page_id
             WHERE r.page_id = ?1 AND b.page_id != ?1",
        )?;
        let mut sources: HashMap<Id, (PageInfo, HashSet<Id>)> = HashMap::new();
        let rows = stmt.query_map([page], |r| {
            Ok((
                r.get::<_, Id>(0)?,
                r.get::<_, Id>(1)?,
                PageInfo {
                    name: r.get(2)?,
                    is_journal: r.get(3)?,
                },
            ))
        })?;
        for row in rows {
            let (block, source, info) = row?;
            sources
                .entry(source)
                .or_insert_with(|| (info, HashSet::new()))
                .1
                .insert(block);
        }

        let mut groups = Vec::new();
        for (source, (info, referencing)) in sources {
            let blocks = load_blocks(&self.conn, source)?;
            let mut refs = Vec::new();
            // The blocks above block `i`, outermost first.
            let mut path = Vec::new();
            let mut i = 0;
            while i < blocks.len() {
                path.truncate(blocks[i].depth);
                if referencing.contains(&blocks[i].id) {
                    // Take the whole subtree; referencing descendants stay inside it.
                    refs.push(reference(&blocks, i, &path));
                    i = subtree_end(&blocks, i);
                } else {
                    path.push(i);
                    i += 1;
                }
            }
            groups.push(LinkedGroup { source: info, refs });
        }
        groups.sort_by(|a, b| {
            let (a, b) = (&a.source, &b.source);
            b.is_journal.cmp(&a.is_journal).then_with(|| {
                if a.is_journal {
                    b.name.cmp(&a.name)
                } else {
                    name_key(&a.name).cmp(&name_key(&b.name))
                }
            })
        });
        Ok(groups)
    }
}

/// A graph's name as it is stored: without the spaces around it.
///
/// # Errors
/// `EmptyName` if nothing is left.
fn trimmed_graph_name(name: &str) -> Result<&str> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::EmptyName);
    }
    Ok(name)
}

/// The rule for a graph's name, in one place: spaces around it are dropped,
/// it is not empty, and no other graph has it. `except` is the graph that
/// is being renamed, which may keep its own name.
///
/// # Errors
/// `EmptyName` or `NameTaken`.
fn graph_name<'a>(conn: &Connection, name: &'a str, except: Option<Id>) -> Result<&'a str> {
    let name = trimmed_graph_name(name)?;
    let taken: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM graph WHERE name = ?1 AND id IS NOT ?2)",
        params![name, except],
        |r| r.get(0),
    )?;
    if taken {
        return Err(Error::NameTaken);
    }
    Ok(name)
}

/// The page with that name, whatever the case: its id and its name as stored.
fn page_named(conn: &Connection, graph: Id, name: &str) -> Result<Option<(Id, String)>> {
    Ok(conn
        .query_row(
            "SELECT id, name FROM page WHERE graph_id = ?1 AND name_key = ?2",
            params![graph, name_key(name)],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

fn page_id(conn: &Connection, graph: Id, name: &str) -> Result<Option<Id>> {
    Ok(page_named(conn, graph, name)?.map(|(id, _)| id))
}

/// The row of the block of `graph` with this id. Two graphs may hold the same
/// id (one export imported twice), so the graph is always asked for.
fn block_id(conn: &Connection, graph: Id, block: Uuid) -> Result<Option<Id>> {
    let mut stmt = conn.prepare_cached(
        "SELECT b.id FROM block b JOIN page p ON p.id = b.page_id
         WHERE b.uuid = ?1 AND p.graph_id = ?2",
    )?;
    Ok(stmt
        .query_row(params![block.as_bytes(), graph], |r| r.get(0))
        .optional()?)
}

/// The page a block of `graph` is on.
///
/// # Errors
/// `NotFound` if `graph` has no such block.
fn block_page(conn: &Connection, graph: Id, block: Id) -> Result<Id> {
    conn.query_row(
        "SELECT b.page_id FROM block b JOIN page p ON p.id = b.page_id
         WHERE b.id = ?1 AND p.graph_id = ?2",
        params![block, graph],
        |r| r.get(0),
    )
    .optional()?
    .ok_or(Error::NotFound)
}

/// The stored pages under `name` in the hierarchy, at any depth, A→Z. One
/// range of the name index holds every key that starts with the name's key
/// and a `/` (`0` is the character after `/`). `is_under` then decides, so
/// the rule for what a hierarchy is stays in `lv-core`.
fn children(conn: &Connection, graph: Id, name: &str) -> Result<Vec<(Id, String)>> {
    let key = name_key(name);
    let mut stmt = conn.prepare_cached(
        "SELECT id, name FROM page
         WHERE graph_id = ?1 AND name_key >= ?2 AND name_key < ?3 ORDER BY name_key",
    )?;
    let rows = stmt.query_map(params![graph, format!("{key}/"), format!("{key}0")], |r| {
        Ok((r.get::<_, Id>(0)?, r.get::<_, String>(1)?))
    })?;
    let mut found = Vec::new();
    for row in rows {
        let (id, child) = row?;
        if is_under(&child, name) {
            found.push((id, child));
        }
    }
    Ok(found)
}

/// A page's blocks in document order (parents before children, siblings by position).
fn load_blocks(conn: &Connection, page: Id) -> Result<Vec<StoredBlock>> {
    let mut stmt = conn
        .prepare("SELECT id, parent_id, position, content, uuid FROM block WHERE page_id = ?1 ORDER BY position DESC, id DESC")?;
    let mut children: HashMap<Option<Id>, Vec<StoredBlock>> = HashMap::new();
    let rows = stmt.query_map([page], |r| {
        Ok(StoredBlock {
            id: r.get(0)?,
            parent: r.get(1)?,
            position: r.get(2)?,
            depth: 0,
            content: r.get(3)?,
            uuid: Uuid::from_bytes(r.get(4)?),
        })
    })?;
    for row in rows {
        let block = row?;
        children.entry(block.parent).or_default().push(block);
    }
    // Depth-first walk. Child lists are in reverse order, so `pop` yields them in order.
    let mut out = Vec::new();
    let mut stack = children.remove(&None).unwrap_or_default();
    while let Some(block) = stack.pop() {
        for mut child in children.remove(&Some(block.id)).unwrap_or_default() {
            child.depth = block.depth + 1;
            stack.push(child);
        }
        out.push(block);
    }
    Ok(out)
}

/// The block `blocks[at]` of a page as a linked reference shows it: the
/// blocks above it, whose places are `path`, and it with everything under it.
fn reference(blocks: &[StoredBlock], at: usize, path: &[usize]) -> LinkedRef {
    let base = blocks[at].depth;
    LinkedRef {
        root: blocks[at].id,
        above: path
            .iter()
            .map(|i| (blocks[*i].uuid, blocks[*i].content.clone()))
            .collect(),
        blocks: blocks[at..subtree_end(blocks, at)]
            .iter()
            .map(|b| Block {
                id: Some(b.uuid),
                depth: b.depth - base,
                content: b.content.clone(),
            })
            .collect(),
    }
}

/// Index just past the subtree that starts at `start`.
fn subtree_end(blocks: &[StoredBlock], start: usize) -> usize {
    let depth = blocks[start].depth;
    blocks[start + 1..]
        .iter()
        .position(|b| b.depth <= depth)
        .map_or(blocks.len(), |n| start + 1 + n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_database_of_another_shape_is_refused() {
        let path = std::env::temp_dir().join(format!("lv-schema-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let db = Db::create(&path, "correct horse", "Personal").unwrap();
        db.conn
            .execute("UPDATE meta SET value = '1' WHERE key = 'schema'", [])
            .unwrap();
        drop(db);
        assert!(matches!(
            Db::open(&path, "correct horse"),
            Err(Error::OldDatabase)
        ));
        std::fs::remove_file(&path).unwrap();
    }

    /// The pages under a page are one range of the name index, not a scan
    /// of every page: the cost does not grow with the graph.
    #[test]
    fn the_pages_under_a_page_are_read_from_the_index() {
        let path = std::env::temp_dir().join(format!("lv-plan-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let db = Db::create(&path, "correct horse", "Personal").unwrap();
        let plan: String = db
            .conn
            .query_row(
                "EXPLAIN QUERY PLAN SELECT id, name FROM page
                 WHERE graph_id = ?1 AND name_key >= ?2 AND name_key < ?3 ORDER BY name_key",
                params![1, "a/", "a0"],
                |r| r.get(3),
            )
            .unwrap();
        assert!(
            plan.contains("USING INDEX") && plan.contains("name_key>? AND name_key<?"),
            "{plan}"
        );
        drop(db);
        std::fs::remove_file(&path).unwrap();
    }
}
