//! Files, stored whole inside the database, in parts. A block points at one
//! with `((file:id))`. A file stays until it is deleted by hand, whether a
//! block points at it or not.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Take};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use lv_core::{Uuid, block_refs, file_refs, name_key, ref_spans};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

use crate::search::FRESHNESS;
use crate::{Db, Error, Id, Result};

/// How many bytes one row holds.
const PART: usize = 256 * 1024;

/// How many bytes are written in one transaction, a whole number of parts.
/// Others can use the database between two of them.
const STEP: usize = 32 * PART;

/// The size of a file that is still being added.
const UNFINISHED: i64 = -1;

/// A stored file, without its contents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileInfo {
    pub id: Uuid,
    pub name: String,
    /// In bytes.
    pub size: i64,
    /// When it was added, in seconds since 1970.
    pub added: i64,
    /// How many blocks point at it.
    pub blocks: usize,
}

/// A file that an import brings in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewFile {
    /// What the imported blocks point at.
    pub id: Uuid,
    pub name: String,
    /// Where it is now.
    pub path: PathBuf,
}

impl NewFile {
    /// The file at `path`, with a new id.
    #[must_use]
    pub fn new(name: String, path: PathBuf) -> Self {
        let id = Uuid::new_v4();
        Self { id, name, path }
    }
}

/// Stores the file at `path` under `name`, and gives its id. The original is
/// only read. The database is locked for one step at a time.
///
/// # Errors
/// `NotAFile` for a folder, `Io` if it can't be read, or a database error.
/// Then nothing is stored.
pub fn add_file(db: &Mutex<Db>, graph: Id, name: &str, path: &Path) -> Result<Uuid> {
    add(db, graph, name, open(path)?)
}

/// Stores `contents`, which were never a file on disk, as [`add_file`] does.
///
/// # Errors
/// Database errors. Then nothing is stored.
pub fn add_contents(db: &Mutex<Db>, graph: Id, name: &str, contents: &[u8]) -> Result<Uuid> {
    add(db, graph, name, contents)
}

fn add(db: &Mutex<Db>, graph: Id, name: &str, from: impl Read) -> Result<Uuid> {
    let id = Uuid::new_v4();
    let row = start_file(&lock(db).conn, graph, id, name, now())?;
    match fill(db, row, from) {
        Ok(()) => Ok(id),
        Err(problem) => {
            // If this fails too, it is removed when the database is next opened.
            lock(db).delete_file(graph, id).ok();
            Err(problem)
        }
    }
}

/// The stored file with the same contents as the one at `path`, whatever its
/// name: the one added last. The contents are only read if a stored file is
/// as long.
///
/// # Errors
/// As for [`add_file`].
pub fn same_file(db: &Mutex<Db>, graph: Id, path: &Path) -> Result<Option<FileInfo>> {
    let mut from = open(path)?;
    let size = i64::try_from(from.limit()).unwrap_or(i64::MAX);
    if !lock(db).files(graph)?.iter().any(|file| file.size == size) {
        return Ok(None);
    }
    let mut md5 = md5::Context::new();
    std::io::copy(&mut from, &mut md5)?;
    let same = lock(db).files_with(graph, Some(&*md5.finalize()))?;
    Ok(same.into_iter().find(|file| file.size == size))
}

/// The contents of a stored file, whole. The database is locked for one step
/// at a time.
///
/// # Errors
/// `NotFound` if `graph` has no such file, or it goes meanwhile. Database
/// errors.
pub fn read_file(db: &Mutex<Db>, graph: Id, file: Uuid) -> Result<Vec<u8>> {
    let sql = "SELECT id, size FROM file WHERE uuid = ?1 AND graph_id = ?2 AND size != ?3";
    let found = params![file.as_bytes(), graph, UNFINISHED];
    let found = lock(db)
        .conn
        .query_row(sql, found, |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    let (row, size): (Id, i64) = found.ok_or(Error::NotFound)?;
    let size = usize::try_from(size).unwrap_or(0);
    let mut bytes = Vec::with_capacity(size);
    while bytes.len() < size {
        let db = lock(db);
        let mut stmt = db.conn.prepare_cached(
            "SELECT data FROM file_part WHERE file_id = ?1 AND position >= ?2
             ORDER BY position LIMIT ?3",
        )?;
        // Every part but the last is full.
        let next = i64::try_from(bytes.len() / PART).unwrap_or(i64::MAX);
        let most = i64::try_from(STEP / PART).unwrap_or(i64::MAX);
        let mut parts = stmt.query(params![row, next, most])?;
        let before = bytes.len();
        while let Some(part) = parts.next()? {
            bytes.extend_from_slice(part.get_ref(0)?.as_blob().unwrap_or_default());
        }
        if bytes.len() == before {
            return Err(Error::NotFound);
        }
    }
    Ok(bytes)
}

/// Opens a file to read no more than it holds now: if it is the database
/// itself, it grows as it is read.
fn open(path: &Path) -> Result<Take<File>> {
    let found = std::fs::metadata(path)?;
    if !found.is_file() {
        return Err(Error::NotAFile);
    }
    Ok(File::open(path)?.take(found.len()))
}

fn lock(db: &Mutex<Db>) -> MutexGuard<'_, Db> {
    db.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Stores the files of an import, all in its own transaction. Such a file is
/// as old as it was where it came from: an import makes nothing fresh.
pub(crate) fn import_files(tx: &Transaction, graph: Id, files: &[NewFile]) -> Result<()> {
    for file in files {
        let from = open(&file.path)?;
        let changed = from.get_ref().metadata()?.modified()?;
        let added = seconds(changed).min(now());
        let row = start_file(tx, graph, file.id, &file.name, added)?;
        write_contents(row, from, |write| write(tx))?;
    }
    Ok(())
}

/// Makes the row of a file that is being added.
fn start_file(conn: &Connection, graph: Id, id: Uuid, name: &str, added: i64) -> Result<Id> {
    // A line break or an escape code in a name is not text to show.
    let name = name.replace(char::is_control, " ");
    conn.execute(
        "INSERT INTO file (uuid, graph_id, name, size, added) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![id.as_bytes(), graph, name, UNFINISHED, added],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Writes the contents, with a transaction and the lock for each step.
fn fill(db: &Mutex<Db>, row: Id, from: impl Read) -> Result<()> {
    write_contents(row, from, |write| {
        let mut db = lock(db);
        let tx = db.conn.transaction()?;
        write(&tx)?;
        Ok(tx.commit()?)
    })
}

/// Writes the contents, and last the size and the MD5: from then on the file
/// counts. `step` runs each write it is given.
fn write_contents(
    row: Id,
    mut from: impl Read,
    mut step: impl FnMut(&dyn Fn(&Connection) -> Result<()>) -> Result<()>,
) -> Result<()> {
    let (mut size, mut position) = (0, 0_i64);
    let (mut bytes, mut md5) = (Vec::new(), md5::Context::new());
    loop {
        bytes.clear();
        let limit = u64::try_from(STEP).unwrap_or(u64::MAX);
        let read = from.by_ref().take(limit).read_to_end(&mut bytes)?;
        if read == 0 {
            break;
        }
        md5.consume(&bytes);
        step(&|conn| {
            let mut stmt = conn.prepare_cached(
                "INSERT INTO file_part (file_id, position, data) VALUES (?1, ?2, ?3)",
            )?;
            for (at, part) in (position..).zip(bytes.chunks(PART)) {
                stmt.execute(params![row, at, part])?;
            }
            Ok(())
        })?;
        position += i64::try_from(bytes.len().div_ceil(PART)).unwrap_or(0);
        size += i64::try_from(read).unwrap_or(0);
    }
    let md5 = md5.finalize();
    step(&|conn| {
        conn.execute(
            "UPDATE file SET size = ?1, md5 = ?2 WHERE id = ?3",
            params![size, &*md5, row],
        )?;
        Ok(())
    })
}

/// A time in seconds since 1970.
fn seconds(time: SystemTime) -> i64 {
    let since = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    i64::try_from(since.as_secs()).unwrap_or(0)
}

fn now() -> i64 {
    seconds(SystemTime::now())
}

impl Db {
    /// Every file of the graph, the one added last first.
    ///
    /// # Errors
    /// Database errors.
    pub fn files(&self, graph: Id) -> Result<Vec<FileInfo>> {
        self.files_with(graph, None)
    }

    /// The files of the graph, all or only those with this MD5.
    fn files_with(&self, graph: Id, md5: Option<&[u8]>) -> Result<Vec<FileInfo>> {
        let mut stmt = self.conn.prepare(
            "SELECT uuid, name, size, added,
                    (SELECT count(*) FROM block_file WHERE file_uuid = f.uuid)
             FROM file f WHERE graph_id = ?1 AND size != ?2 AND (?3 IS NULL OR md5 = ?3)
             ORDER BY id DESC",
        )?;
        let files = stmt.query_map(params![graph, UNFINISHED, md5], |r| {
            Ok(FileInfo {
                id: Uuid::from_bytes(r.get(0)?),
                name: r.get(1)?,
                size: r.get(2)?,
                added: r.get(3)?,
                blocks: usize::try_from(r.get::<_, i64>(4)?).unwrap_or(0),
            })
        })?;
        Ok(files.collect::<rusqlite::Result<_>>()?)
    }

    /// Up to `limit` files whose name has every word of `query`, in any order,
    /// whatever the case. Names that hold the words as typed come first, then
    /// the hottest, then the file added last. With nothing typed, all fit.
    ///
    /// # Errors
    /// Database errors.
    pub fn offer_files(&self, graph: Id, query: &str, limit: usize) -> Result<Vec<FileInfo>> {
        let phrase = name_key(query.trim());
        let now = now();
        let mut found = self.files(graph)?;
        found.retain(|file| {
            let name = name_key(&file.name);
            phrase.split_whitespace().all(|word| name.contains(word))
        });
        // The order of `files` stays where these are equal.
        found.sort_by_cached_key(|file| {
            let as_typed = name_key(&file.name).contains(&phrase);
            Reverse((as_typed, heat(file, now)))
        });
        found.truncate(limit);
        Ok(found)
    }

    /// The names of the files with these ids. An id without a file in
    /// `graph` is left out.
    ///
    /// # Errors
    /// Database errors.
    pub fn file_names(
        &self,
        graph: Id,
        ids: impl IntoIterator<Item = Uuid>,
    ) -> Result<HashMap<Uuid, String>> {
        let mut stmt = self
            .conn
            .prepare_cached("SELECT name FROM file WHERE uuid = ?1 AND graph_id = ?2")?;
        let mut names = HashMap::new();
        for id in ids {
            let name = stmt
                .query_row(params![id.as_bytes(), graph], |r| r.get(0))
                .optional()?;
            if let Some(name) = name {
                names.insert(id, name);
            }
        }
        Ok(names)
    }

    /// `text` as it is read, for showing only: a link with its own text is
    /// that text, and a reference to a file is its name. Other links stay as
    /// written, and so does a reference to a file that is gone.
    ///
    /// # Errors
    /// Database errors.
    pub fn text_to_read(&self, graph: Id, mut text: String) -> Result<String> {
        // Nearly every text: nothing to look for.
        if !text.contains("((") {
            return Ok(text);
        }
        let files = file_refs(&text);
        let names = self.file_names(graph, files.iter().map(|file| file.id))?;
        let label = |label: Option<Range<usize>>| label.map(|at| text[at].to_string());
        let pages = ref_spans(&text)
            .into_iter()
            .map(|l| (l.range, label(l.label)));
        let blocks = block_refs(&text)
            .into_iter()
            .map(|l| (l.range, label(l.label)));
        let files = files.into_iter().map(|file| {
            let name = || names.get(&file.id).cloned();
            (file.range, label(file.label).or_else(name))
        });
        let mut parts: Vec<_> = pages.chain(blocks).chain(files).collect();
        parts.sort_by_key(|(range, _)| Reverse(range.start));
        for (range, shown) in parts {
            if let Some(shown) = shown {
                text.replace_range(range, &shown);
            }
        }
        Ok(text)
    }

    /// The small picture of a file. `None`: none was made yet. Empty: none can
    /// be made.
    ///
    /// # Errors
    /// `NotFound` if `graph` has no such file. Database errors.
    pub fn thumbnail(&self, graph: Id, file: Uuid) -> Result<Option<Vec<u8>>> {
        let sql = "SELECT thumbnail FROM file WHERE uuid = ?1 AND graph_id = ?2";
        let mut stmt = self.conn.prepare_cached(sql)?;
        let found = stmt.query_row(params![file.as_bytes(), graph], |r| r.get(0));
        found.optional()?.ok_or(Error::NotFound)
    }

    /// Keeps the small picture of a file. Empty if none can be made. Nothing
    /// happens if the file is gone.
    ///
    /// # Errors
    /// Database errors.
    pub fn set_thumbnail(&mut self, graph: Id, file: Uuid, picture: &[u8]) -> Result<()> {
        self.conn.execute(
            "UPDATE file SET thumbnail = ?1 WHERE uuid = ?2 AND graph_id = ?3",
            params![picture, file.as_bytes(), graph],
        )?;
        Ok(())
    }

    /// Deletes a file for good, and makes the database smaller. The blocks
    /// that point at it are not changed.
    ///
    /// # Errors
    /// `NotFound` if `graph` has no such file.
    pub fn delete_file(&mut self, graph: Id, file: Uuid) -> Result<()> {
        // Its parts go with it (ON DELETE CASCADE).
        let gone = self.conn.execute(
            "DELETE FROM file WHERE uuid = ?1 AND graph_id = ?2",
            params![file.as_bytes(), graph],
        )?;
        if gone == 0 {
            return Err(Error::NotFound);
        }
        give_back_space(&self.conn)
    }

    /// The integrity rules for files: no two have one id, and the parts of
    /// each are numbered without a gap and add up to its size.
    pub(crate) fn check_files(&self, graph: Id) -> Result<Option<String>> {
        let broken: Option<String> = self
            .conn
            .query_row(
                "SELECT name FROM file f LEFT JOIN file_part p ON p.file_id = f.id
                 WHERE graph_id = ?1 AND size != ?2 GROUP BY f.id
                 HAVING md5 IS NULL OR size != coalesce(sum(length(data)), 0)
                     OR count(p.id) != coalesce(max(position) + 1, 0)
                 UNION ALL
                 SELECT name FROM file WHERE graph_id = ?1 GROUP BY uuid HAVING count(*) > 1",
                [graph, UNFINISHED],
                |r| r.get(0),
            )
            .optional()?;
        Ok(broken.map(|name| format!("the file \"{name}\" is not whole, or its id is used twice")))
    }
}

/// The heat of a file, as for a block: how many blocks point at it, and more
/// if it was added lately.
fn heat(file: &FileInfo, now: i64) -> usize {
    let fresh = FRESHNESS
        .iter()
        .find(|(days, _)| file.added > now - i64::from(*days) * 86400);
    file.blocks + fresh.map_or(0, |(_, heat)| *heat as usize)
}

/// Removes files that were being added when the app was killed. Without one
/// nothing is written, so a database that can't be written to still opens.
pub(crate) fn remove_unfinished(conn: &Connection) -> Result<()> {
    let some: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM file WHERE size = ?1)",
        [UNFINISHED],
        |r| r.get(0),
    )?;
    if some {
        conn.execute("DELETE FROM file WHERE size = ?1", [UNFINISHED])?;
        give_back_space(conn)?;
    }
    Ok(())
}

/// Makes the database smaller by what was deleted.
fn give_back_space(conn: &Connection) -> Result<()> {
    // Each step frees one page, so it must be run to its end.
    let mut stmt = conn.prepare("PRAGMA incremental_vacuum")?;
    let mut steps = stmt.query([])?;
    while steps.next()?.is_some() {}
    Ok(())
}

#[cfg(test)]
mod tests {
    use lv_core::{file_ref_text, parse};

    use super::*;

    /// What the `md5` command says about the file below.
    const MD5: &str = "15428f5d61f3ac49efba7869fab9faba";

    #[test]
    fn files_are_stored_whole_and_stay_until_deleted() {
        let dir = std::env::temp_dir().join(format!("lv-files-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir(&dir).unwrap();
        let (path, from) = (dir.join("test.db"), dir.join("dropped"));
        let db = Mutex::new(Db::create(&path, "correct horse", "Personal").unwrap());
        let graph = lock(&db).last_graph().unwrap().id;
        let length = || std::fs::metadata(&path).unwrap().len();
        let empty = length();

        // Longer than one step, with a last part that is not full.
        let bytes: Vec<u8> = (0..=250u8).cycle().take(STEP + PART + 7).collect();
        std::fs::write(&from, &bytes).unwrap();
        let long = add_file(&db, graph, "Yoga plan.pdf", &from).unwrap();
        assert_eq!(read_file(&db, graph, long).unwrap(), bytes);

        // The same contents are found whatever the name, in the same graph.
        let same = |graph: Id| same_file(&db, graph, &from).unwrap().map(|file| file.id);
        assert_eq!((same(graph), same(graph + 1)), (Some(long), None));
        let sql = "SELECT lower(hex(md5)) FROM file";
        let md5: String = lock(&db).conn.query_row(sql, [], |r| r.get(0)).unwrap();
        assert_eq!(md5, MD5);
        // As long, but not the same.
        std::fs::write(&from, vec![1; bytes.len()]).unwrap();
        assert_eq!(same(graph), None);
        // From memory it is the same file.
        let kept = add_contents(&db, graph, "Tree pose.png", &vec![1; bytes.len()]).unwrap();
        assert_eq!(same(graph), Some(kept));
        lock(&db).delete_file(graph, kept).unwrap();
        assert!(same_file(&db, graph, &dir).is_err());

        std::fs::write(&from, "").unwrap();
        let none = add_file(&db, graph, "a\nb\u{1b}.csv", &from).unwrap();
        assert_eq!(read_file(&db, graph, none).unwrap(), b"");
        for (name, path) in [("folder", dir.clone()), ("gone", dir.join("gone"))] {
            let problem = add_file(&db, graph, name, &path).unwrap_err();
            assert_eq!(matches!(problem, Error::NotAFile), name == "folder");
        }

        // The names are in the list, in texts and in search.
        let text = format!("- Tree pose {}\n- Mountain pose", file_ref_text(long));
        let work = {
            let mut db = lock(&db);
            db.save_page(graph, "Balance", &parse(&text), None).unwrap();
            db.create_graph("Work").unwrap().id
        };
        let listed = |db: &Db| -> Vec<(String, i64, usize)> {
            let files = db.files(graph).unwrap().into_iter();
            files.map(|f| (f.name, f.size, f.blocks)).collect()
        };
        let size = i64::try_from(bytes.len()).unwrap();
        let both = [
            ("a b .csv".to_string(), 0, 0),
            ("Yoga plan.pdf".to_string(), size, 1),
        ];
        assert_eq!(listed(&lock(&db)), both);
        let found = |db: &Db, graph: Id, words: &[&str]| -> Vec<String> {
            let hits = db.search_text(graph, words, &words.join(" "), 9).unwrap();
            hits.into_iter().map(|hit| hit.content).collect()
        };
        assert_eq!(
            found(&lock(&db), graph, &["PLAN", "yo"]),
            ["Tree pose Yoga plan.pdf"]
        );
        let hits = lock(&db).search_text(graph, &["pose"], "pose", 9).unwrap();
        let files: Vec<_> = hits.into_iter().flat_map(|hit| hit.files).collect();
        assert_eq!(files, [(long, "Yoga plan.pdf".to_string())]);
        // Found by its text and by its file, it is listed once.
        assert_eq!(found(&lock(&db), graph, &["pose"]).len(), 2);
        assert_eq!(found(&lock(&db), work, &["plan"]), [""; 0]);
        // Of a link with its own text only that is read.
        let id = file_ref_text(long);
        let read = lock(&db).text_to_read(graph, format!("[a]{id} {id} [b]((B)) [[B]]"));
        assert_eq!(read.unwrap(), "a Yoga plan.pdf b [[B]]");
        assert_eq!(lock(&db).files(work).unwrap(), []);
        assert!(lock(&db).delete_file(work, long).is_err());

        // What was cut off is removed at the next start. What no block
        // points at stays.
        let row = start_file(&lock(&db).conn, graph, Uuid::new_v4(), "cut off", 0).unwrap();
        let part = "INSERT INTO file_part (file_id, position, data) VALUES (?1, 0, x'00')";
        lock(&db).conn.execute(part, [row]).unwrap();
        assert_eq!(listed(&lock(&db)), both);
        drop(db);
        let db = Mutex::new(Db::open(&path, "correct horse").unwrap());
        assert_eq!(listed(&lock(&db)), both);
        let rows = "SELECT count(*) FROM file";
        let rows: i64 = lock(&db).conn.query_row(rows, [], |r| r.get(0)).unwrap();
        assert_eq!(rows, 2);

        // Deleted, its space is given back and the reference stays as written.
        lock(&db).delete_file(graph, long).unwrap();
        assert_eq!(listed(&lock(&db)), both[..1]);
        assert!(length() < empty + STEP as u64 / 10, "{}", length());
        let page = lock(&db).load_page(graph, "Balance").unwrap();
        assert!(page.blocks[0].content.ends_with(&file_ref_text(long)));
        lock(&db).check_integrity(graph, None).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_thumbnail_is_kept_with_its_file() {
        let name = format!("lv-thumbnail-{}", std::process::id());
        let (path, from) = (
            std::env::temp_dir().join(format!("{name}.db")),
            std::env::temp_dir().join(name),
        );
        std::fs::remove_file(&path).ok();
        std::fs::write(&from, b"").unwrap();
        let db = Mutex::new(Db::create(&path, "correct horse", "Personal").unwrap());
        let graph = lock(&db).last_graph().unwrap().id;
        let id = add_file(&db, graph, "Tree pose.png", &from).unwrap();
        assert_eq!(read_file(&db, graph, id).unwrap(), b"");
        let of = |graph: Id, id: Uuid| lock(&db).thumbnail(graph, id);
        assert_eq!(of(graph, id).unwrap(), None);
        for picture in [&b"small"[..], b""] {
            lock(&db).set_thumbnail(graph, id, picture).unwrap();
            assert_eq!(of(graph, id).unwrap().as_deref(), Some(picture));
        }
        // Not from another graph, and not once the file is gone.
        assert!(matches!(of(graph + 1, id), Err(Error::NotFound)));
        lock(&db).delete_file(graph, id).unwrap();
        lock(&db).set_thumbnail(graph, id, b"late").unwrap();
        assert!(matches!(of(graph, id), Err(Error::NotFound)));
        let read = read_file(&db, graph, id);
        assert!(matches!(read, Err(Error::NotFound)));
        std::fs::remove_file(&from).unwrap();
        std::fs::remove_file(&path).unwrap();
    }

    /// An import stores its files with its pages: all of them or nothing.
    #[test]
    fn an_import_brings_its_files() {
        let dir = std::env::temp_dir().join(format!("lv-import-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir(&dir).unwrap();
        let db = Db::create(&dir.join("test.db"), "correct horse", "Personal").unwrap();
        let db = Mutex::new(db);
        let new = |name: &str, bytes: &[u8]| {
            let path = dir.join(name);
            std::fs::write(&path, bytes).unwrap();
            NewFile::new(name.to_string(), path)
        };
        // Longer than one step, and last changed long ago.
        let long = vec![7; STEP + 1];
        let files = [new("plan.pdf", &long), new("empty.csv", b"")];
        let old = File::options().write(true).open(&files[0].path).unwrap();
        old.set_modified(UNIX_EPOCH + std::time::Duration::from_secs(1000))
            .unwrap();
        let text = format!("- see {}", file_ref_text(files[0].id));
        let pages = [("A".to_string(), parse(&text))];

        let out = lock(&db).import_graph("Yoga", &pages, &files).unwrap();
        assert_eq!((out.blocks, out.files), (1, 2));
        assert_eq!(read_file(&db, out.graph.id, files[0].id).unwrap(), long);
        let listed = lock(&db).files(out.graph.id).unwrap();
        let plan = listed.iter().find(|file| file.name == "plan.pdf").unwrap();
        assert_eq!((plan.id, plan.added, plan.blocks), (files[0].id, 1000, 1));
        let same = same_file(&db, out.graph.id, &files[0].path).unwrap();
        assert_eq!(same.as_ref(), Some(plan));
        // Nobody makes thumbnails yet.
        let sql = "SELECT count(*) FROM file WHERE thumbnail IS NOT NULL";
        let made: i64 = lock(&db).conn.query_row(sql, [], |r| r.get(0)).unwrap();
        assert_eq!(made, 0);

        // The second one is gone: neither the first nor the graph is kept.
        let mut again = files.clone().map(|f| NewFile::new(f.name, f.path));
        again[1].path = dir.join("gone");
        let failed = lock(&db).import_graph("Again", &pages, &again);
        assert!(matches!(failed, Err(Error::Io(_))));
        assert_eq!(lock(&db).graphs().unwrap().len(), 2);
        let rows = "SELECT count(*) FROM file";
        let rows: i64 = lock(&db).conn.query_row(rows, [], |r| r.get(0)).unwrap();
        assert_eq!(rows, 2);
        drop(db);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn files_are_offered_by_heat_and_by_name() {
        let path = std::env::temp_dir().join(format!("lv-offer-{}.db", std::process::id()));
        let from = path.with_extension("dropped");
        std::fs::remove_file(&path).ok();
        std::fs::write(&from, "x").unwrap();
        let db = Mutex::new(Db::create(&path, "correct horse", "Personal").unwrap());
        let graph = lock(&db).last_graph().unwrap().id;
        let ages = [
            ("loved plan.pdf", 90),
            ("old plan.pdf", 90),
            ("Plan ÉTÉ.pdf", 20),
            ("b.csv", 0),
        ];
        for (name, days) in ages {
            let id = add_file(&db, graph, name, &from).unwrap();
            let mut db = lock(&db);
            let sql = "UPDATE file SET added = added - ?1 * 86400 WHERE uuid = ?2";
            db.conn.execute(sql, params![days, id.as_bytes()]).unwrap();
            if days == 90 && name.starts_with("loved") {
                let file = file_ref_text(id);
                let text = format!("- {file}\n- {file}");
                db.save_page(graph, "A", &parse(&text), None).unwrap();
            }
        }
        let offered = |query: &str, limit| -> Vec<String> {
            let files = lock(&db).offer_files(graph, query, limit).unwrap();
            files.into_iter().map(|file| file.name).collect()
        };
        // Freshness 3, then two links, then freshness 1, then no heat.
        let all = ["b.csv", "loved plan.pdf", "Plan ÉTÉ.pdf", "old plan.pdf"];
        assert_eq!(offered("", 9), all);
        assert_eq!(offered(" ", 2), all[..2]);
        // Any part of the name, from one letter on, in any language.
        assert_eq!(offered("B", 9), ["b.csv"]);
        assert_eq!(offered("pdf été", 9), ["Plan ÉTÉ.pdf"]);
        assert_eq!(offered("ld plan", 9), ["old plan.pdf"]);
        // As typed comes before a hotter one that has the letters apart.
        let typed = ["loved plan.pdf", "old plan.pdf", "Plan ÉTÉ.pdf"];
        assert_eq!(offered("d p", 9), typed);
        assert_eq!(offered("old p", 9), ["old plan.pdf"]);
        assert_eq!(offered("xyz", 9), [""; 0]);
        let work = lock(&db).create_graph("Work").unwrap().id;
        assert_eq!(lock(&db).offer_files(work, "", 9).unwrap(), []);
        drop(db);
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_file(&from).unwrap();
    }
}
