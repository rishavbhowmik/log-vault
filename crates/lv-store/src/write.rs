//! All writes. Each public function is one transaction.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use lv_core::{
    Block, Uuid, block_refs, file_refs, is_journal_name, is_under, is_valid_name, moved, name_key,
    ref_spans, rewrite_refs, state_index,
};
use rusqlite::{OptionalExtension, Transaction, params};

use crate::file::import_files;
use crate::{
    Db, Error, GraphInfo, Id, ImportOutcome, NewFile, Outcome, PageInfo, Result, StoredBlock,
    block_id, block_page, children, graph_name, load_blocks, new_block_id, page_id, page_named,
    subtree_end,
};

/// A block to store.
struct Planned<'a> {
    /// The stored block it is, if it is one.
    old: Option<&'a StoredBlock>,
    /// The id to store a new block with. `None` makes one.
    uuid: Option<Uuid>,
    depth: usize,
    content: &'a str,
    /// It comes from an import: storing it is not an edit.
    imported: bool,
}

impl Db {
    /// Replaces a page's own blocks with `new`. Only changed blocks are written.
    ///
    /// `open` is the page currently open in the editor; it is never removed.
    ///
    /// # Errors
    /// Database errors.
    pub fn save_page(
        &mut self,
        graph: Id,
        name: &str,
        new: &[Block],
        open: Option<&str>,
    ) -> Result<Outcome> {
        let tx = self.conn.transaction()?;
        let mut out = Outcome::default();
        let page = match page_id(&tx, graph, name)? {
            Some(id) => id,
            None if new.is_empty() => return Ok(out),
            None => ensure_page(&tx, graph, name)?.0,
        };
        let old = load_blocks(&tx, page)?;
        let plan = planned(&old, new, 0);

        let mut lost = BTreeSet::from([page]);
        write_blocks(&tx, graph, page, &old, &plan, &mut out, &mut lost)?;
        sweep(&tx, &lost, open, &mut out)?;
        tx.commit()?;
        self.debug_check(graph, open);
        Ok(out)
    }

    /// Replaces the sibling subtrees rooted at `roots` (as shown in a linked
    /// reference) with `new`, whose depths are relative to the roots.
    /// Blocks outside those subtrees keep their ids and their text; a later
    /// sibling may get a new position.
    ///
    /// Returns the new top-level block ids, to use as `roots` next time.
    ///
    /// # Errors
    /// `NotFound` if `roots` are no longer adjacent siblings of one page in `graph`.
    pub fn save_subtree(
        &mut self,
        graph: Id,
        roots: &[Id],
        new: &[Block],
        open: Option<&str>,
    ) -> Result<(Outcome, Vec<Id>)> {
        let tx = self.conn.transaction()?;
        let first = *roots.first().ok_or(Error::NotFound)?;
        let page = block_page(&tx, graph, first)?;
        let old = load_blocks(&tx, page)?;

        // Locate the range [start, end) the roots cover, and check they are
        // exactly its top-level blocks.
        let start = old
            .iter()
            .position(|b| b.id == first)
            .ok_or(Error::NotFound)?;
        let base = old[start].depth;
        let mut end = start;
        for root in roots {
            if old
                .get(end)
                .is_none_or(|b| b.id != *root || b.depth != base)
            {
                return Err(Error::NotFound);
            }
            end = subtree_end(&old, end);
        }

        let inside = &old[start..end];
        let mut plan: Vec<Planned> = old[..start].iter().map(keep).collect();
        plan.extend(planned(inside, new, base));
        plan.extend(old[end..].iter().map(keep));

        let mut out = Outcome::default();
        let mut lost = BTreeSet::from([page]);
        let ids = write_blocks(&tx, graph, page, &old, &plan, &mut out, &mut lost)?;
        let new_roots = new
            .iter()
            .zip(&ids[start..])
            .filter(|(b, _)| b.depth == 0)
            .map(|(_, id)| *id)
            .collect();
        sweep(&tx, &lost, open, &mut out)?;
        tx.commit()?;
        self.debug_check(graph, open);
        Ok((out, new_roots))
    }

    /// Call when the editor leaves a page: removes it if it has no content and
    /// no references. Returns the page if it was removed.
    ///
    /// # Errors
    /// Database errors.
    pub fn leave_page(&mut self, graph: Id, name: &str) -> Result<Option<PageInfo>> {
        let tx = self.conn.transaction()?;
        let mut out = Outcome::default();
        if let Some(page) = page_id(&tx, graph, name)? {
            sweep(&tx, &BTreeSet::from([page]), None, &mut out)?;
        }
        tx.commit()?;
        self.debug_check(graph, None);
        Ok(out.removed.pop())
    }

    /// Renames a page, and with it every page under it in the hierarchy:
    /// `old/x` becomes `new/x`. Every link to a renamed page is rewritten,
    /// whatever its case. Only blocks in the reference index for those pages
    /// are touched. `old` and `new` may differ in case only.
    ///
    /// If a new name is taken by another page: fails with `MergeNeeded`
    /// unless `merge` is set, in which case the renamed page's blocks move to
    /// the end of that page, and the renamed page is removed.
    ///
    /// # Errors
    /// `EmptyName`, `InvalidName`, `DateName`, `JournalRename`, `StateRename`,
    /// `NotFound`, `MergeNeeded`. `ChildNames` if a page under `old` could not be a page
    /// under `new`.
    pub fn rename_page(
        &mut self,
        graph: Id,
        old: &str,
        new: &str,
        merge: bool,
        open: Option<&str>,
    ) -> Result<Outcome> {
        if new.is_empty() {
            return Err(Error::EmptyName);
        }
        if !is_valid_name(new) || new == old {
            return Err(Error::InvalidName);
        }
        if is_journal_name(new) {
            return Err(Error::DateName);
        }
        if is_journal_name(old) {
            return Err(Error::JournalRename);
        }
        // `TODO` as a plain word is always the page TODO: no other name fits it.
        if state_index(old).is_some() {
            return Err(Error::StateRename);
        }
        let tx = self.conn.transaction()?;

        // The pages that get a new name: the page, then the pages under it.
        let mut moving: Vec<(Id, String)> = page_id(&tx, graph, old)?
            .map(|id| (id, new.to_string()))
            .into_iter()
            .collect();
        for (id, name) in children(&tx, graph, old)? {
            let to = moved(&name, old, new).ok_or(Error::ChildNames)?;
            if !is_valid_name(&to) || !is_under(&to, new) {
                return Err(Error::ChildNames);
            }
            moving.push((id, to));
        }
        if moving.is_empty() {
            return Err(Error::NotFound);
        }

        // New names that other pages have. A page that is renamed itself
        // makes room: `a` to `a/b` while `a/b` goes to `a/b/b`.
        let ids: BTreeSet<Id> = moving.iter().map(|(id, _)| *id).collect();
        let mut taken = Vec::new();
        for (_, to) in &moving {
            if let Some((id, name)) = page_named(&tx, graph, to)?
                && !ids.contains(&id)
            {
                taken.push(name);
            }
        }
        if !merge && !taken.is_empty() {
            return Err(Error::MergeNeeded {
                name: taken.swap_remove(0),
                more: taken.len(),
            });
        }

        let mut out = Outcome {
            renamed: moving.len(),
            ..Outcome::default()
        };
        // Each block once, even if it links to several of the pages.
        let mut referencing: BTreeMap<Id, String> = BTreeMap::new();
        for id in &ids {
            let mut stmt = tx.prepare_cached(
                "SELECT b.id, b.content FROM block b JOIN block_ref r ON r.block_id = b.id WHERE r.page_id = ?1",
            )?;
            let rows = stmt.query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?;
            for row in rows {
                let (block, content) = row?;
                referencing.insert(block, content);
            }
        }
        for (block, content) in referencing {
            if let Some(rewritten) = rewrite_refs(&content, old, new) {
                tx.execute(
                    "UPDATE block SET content = ?1 WHERE id = ?2",
                    params![rewritten, block],
                )?;
                out.updated += 1;
            }
        }

        // A renamed page may have the new name of another: `a/b` when `a`
        // goes to `a/b`, or when `a/b/c` goes up as `a/b` becomes `a`. It
        // must move on first. Names get longer or shorter all together, so
        // going from the far end does that: longest first when they grow,
        // shortest first when they shrink.
        let grows = name_key(new).len() > name_key(old).len();
        moving.sort_by_key(|(_, to)| {
            let len = name_key(to).len();
            if grows { usize::MAX - len } else { len }
        });
        for (id, to) in moving {
            match page_id(&tx, graph, &to)? {
                Some(target) if target != id => merge_pages(&tx, id, target)?,
                _ => {
                    tx.execute(
                        "UPDATE page SET name = ?1, name_key = ?2 WHERE id = ?3",
                        params![to, name_key(&to), id],
                    )?;
                }
            }
        }
        tx.commit()?;
        let open = open.map(|open| moved(open, old, new).unwrap_or(open.to_string()));
        self.debug_check(graph, open.as_deref());
        Ok(out)
    }

    /// Writes `pages` (name and blocks), and the `files` they point at, into a
    /// new graph called `name`. Never touches an existing graph. All or nothing: on any error the database
    /// is as it was.
    ///
    /// Pages without blocks are not stored; references create pages as usual.
    ///
    /// # Errors
    /// `NameTaken` if a graph has that name. `EmptyName` for an empty graph name.
    /// `InvalidName` for a page name that is not allowed, or the same page twice.
    /// `Io` or `NotAFile` for a file that can't be read.
    pub fn import_graph(
        &mut self,
        name: &str,
        pages: &[(String, Vec<Block>)],
        files: &[NewFile],
    ) -> Result<ImportOutcome> {
        let tx = self.conn.transaction()?;
        let name = graph_name(&tx, name, None)?;
        tx.execute("INSERT INTO graph (name) VALUES (?1)", [name])?;
        let graph = GraphInfo {
            id: tx.last_insert_rowid(),
            name: name.to_string(),
        };
        let out = fill(&tx, graph, pages, files)?;
        tx.commit()?;
        self.debug_check(out.graph.id, None);
        Ok(out)
    }

    /// Like [`Db::import_graph`], but into a graph that exists and has no
    /// pages yet: the first graph of a database just created.
    ///
    /// # Errors
    /// `NotFound` if there is no such graph, `NotEmpty` if it has pages.
    /// `InvalidName` for a page name that is not allowed, or the same page twice.
    /// `Io` or `NotAFile` for a file that can't be read.
    pub fn import_into(
        &mut self,
        graph: Id,
        pages: &[(String, Vec<Block>)],
        files: &[NewFile],
    ) -> Result<ImportOutcome> {
        let tx = self.conn.transaction()?;
        let name: Option<String> = tx
            .query_row("SELECT name FROM graph WHERE id = ?1", [graph], |r| {
                r.get(0)
            })
            .optional()?;
        let name = name.ok_or(Error::NotFound)?;
        if tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM page WHERE graph_id = ?1)",
            [graph],
            |r| r.get(0),
        )? {
            return Err(Error::NotEmpty);
        }
        let out = fill(&tx, GraphInfo { id: graph, name }, pages, files)?;
        tx.commit()?;
        self.debug_check(graph, None);
        Ok(out)
    }

    /// Debug builds re-verify every integrity rule after every write.
    #[cfg_attr(not(debug_assertions), allow(clippy::unused_self))]
    fn debug_check(&self, graph: Id, open: Option<&str>) {
        #[cfg(debug_assertions)]
        if let Err(problem) = self.check_integrity(graph, open) {
            panic!("integrity violated: {problem}");
        }
        #[cfg(not(debug_assertions))]
        let _ = (graph, open);
    }
}

/// Moves the blocks of page `from` to the end of page `into`, points every
/// reference at `into`, and removes `from`.
fn merge_pages(tx: &Transaction, from: Id, into: Id) -> Result<()> {
    // Append the top-level blocks after the target's.
    tx.execute(
        "UPDATE block SET position = position + (
             SELECT COALESCE(MAX(position) + 1, 0) FROM block WHERE page_id = ?2 AND parent_id IS NULL
         ) WHERE page_id = ?1 AND parent_id IS NULL",
        params![from, into],
    )?;
    tx.execute(
        "UPDATE block SET page_id = ?2 WHERE page_id = ?1",
        params![from, into],
    )?;
    // A block may already reference both pages: keep one index row.
    tx.execute(
        "UPDATE OR IGNORE block_ref SET page_id = ?2 WHERE page_id = ?1",
        params![from, into],
    )?;
    tx.execute("DELETE FROM block_ref WHERE page_id = ?1", [from])?;
    tx.execute("DELETE FROM page WHERE id = ?1", [from])?;
    Ok(())
}

/// A stored block that stays exactly as it is.
fn keep(b: &StoredBlock) -> Planned<'_> {
    Planned {
        old: Some(b),
        uuid: None,
        depth: b.depth,
        content: &b.content,
        imported: false,
    }
}

/// Which of the blocks `old` each block of `new` is: the one with its id.
/// Nothing is guessed. Any other block is a new one. `base` is added to the
/// depths of `new`.
fn planned<'a>(old: &'a [StoredBlock], new: &'a [Block], base: usize) -> Vec<Planned<'a>> {
    let mut by_id: HashMap<Uuid, &StoredBlock> = old.iter().map(|b| (b.uuid, b)).collect();
    new.iter()
        .map(|b| Planned {
            // Taken out, so an id given twice finds its block once.
            old: b.id.and_then(|id| by_id.remove(&id)),
            uuid: b.id,
            depth: base + b.depth,
            content: &b.content,
            imported: false,
        })
        .collect()
}

/// Returns the page's id, creating the page if needed (`true` if created).
/// A page with that name in another case is that page; it keeps its name.
fn ensure_page(tx: &Transaction, graph: Id, name: &str) -> Result<(Id, bool)> {
    if let Some(id) = page_id(tx, graph, name)? {
        return Ok((id, false));
    }
    tx.execute(
        "INSERT INTO page (graph_id, name, name_key, is_journal) VALUES (?1, ?2, ?3, ?4)",
        params![graph, name, name_key(name), is_journal_name(name)],
    )?;
    Ok((tx.last_insert_rowid(), true))
}

/// Makes the page's blocks equal `plan`, writing only rows that differ from
/// `old`, and keeps the reference index in step. Returns the id of every
/// planned block, in order. Pages that lost a reference are added to `lost`.
fn write_blocks(
    tx: &Transaction,
    graph: Id,
    page: Id,
    old: &[StoredBlock],
    plan: &[Planned],
    out: &mut Outcome,
    lost: &mut BTreeSet<Id>,
) -> Result<Vec<Id>> {
    let mut ids = Vec::with_capacity(plan.len());
    let mut path: Vec<Id> = Vec::new(); // the blocks above the current one, outermost first
    let mut next_position: Vec<i64> = Vec::new(); // per depth, under the current parent

    for planned in plan {
        let content = planned.content;
        let depth = planned.depth.min(path.len());
        path.truncate(depth);
        next_position.truncate(depth + 1);
        if next_position.len() == depth {
            next_position.push(0);
        }
        let parent = path.last().copied();
        let position = next_position[depth];
        next_position[depth] += 1;

        let id = if let Some(before) = planned.old {
            if before.parent != parent || before.position != position || before.content != content {
                // Another place on the page is not an edit: only new text is.
                tx.execute(
                    "UPDATE block SET parent_id = ?1, position = ?2, content = ?3,
                     edited = CASE WHEN content = ?3 THEN edited ELSE unixepoch() END
                     WHERE id = ?4",
                    params![parent, position, content, before.id],
                )?;
                out.updated += 1;
            }
            if before.content != content {
                for index in ["block_link", "block_file"] {
                    tx.prepare_cached(&format!("DELETE FROM {index} WHERE block_id = ?1"))?
                        .execute([before.id])?;
                }
                index_block(tx, graph, before.id, content, out, lost)?;
            }
            before.id
        } else {
            // No two blocks of a graph have one id. An id that is in use, on
            // this page or another, is not given to a second block.
            let uuid = match planned.uuid {
                Some(uuid) if block_id(tx, graph, uuid)?.is_none() => uuid,
                _ => new_block_id(),
            };
            tx.prepare_cached(
                "INSERT INTO block (uuid, page_id, parent_id, position, content, edited)
                 VALUES (?1, ?2, ?3, ?4, ?5, iif(?6, NULL, unixepoch()))",
            )?
            .execute(params![
                uuid.as_bytes(),
                page,
                parent,
                position,
                content,
                planned.imported
            ])?;
            out.inserted += 1;
            let id = tx.last_insert_rowid();
            index_block(tx, graph, id, content, out, lost)?;
            id
        };
        ids.push(id);
        path.push(id);
    }

    let kept: HashSet<Id> = ids.iter().copied().collect();
    for gone in old.iter().filter(|b| !kept.contains(&b.id)) {
        lost.extend(ref_targets(tx, gone.id)?);
        // The index rows go with the block (ON DELETE CASCADE).
        tx.execute("DELETE FROM block WHERE id = ?1", [gone.id])?;
        out.deleted += 1;
    }
    Ok(ids)
}

fn ref_targets(tx: &Transaction, block: Id) -> Result<BTreeSet<Id>> {
    let mut stmt = tx.prepare_cached("SELECT page_id FROM block_ref WHERE block_id = ?1")?;
    let targets = stmt
        .query_map([block], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(targets)
}

/// Makes the index rows of one block match its content.
fn index_block(
    tx: &Transaction,
    graph: Id,
    block: Id,
    content: &str,
    out: &mut Outcome,
    lost: &mut BTreeSet<Id>,
) -> Result<()> {
    let before = ref_targets(tx, block)?;
    let mut after = BTreeSet::new();
    // In the order written: the first spelling of a new name is its name.
    for link in ref_spans(content) {
        let (page, created) = ensure_page(tx, graph, &link.name)?;
        if created {
            out.created.push(link.name);
        }
        after.insert(page);
    }
    for page in before.difference(&after) {
        tx.execute(
            "DELETE FROM block_ref WHERE block_id = ?1 AND page_id = ?2",
            params![block, page],
        )?;
        lost.insert(*page);
    }
    for page in after.difference(&before) {
        tx.execute(
            "INSERT INTO block_ref (block_id, page_id) VALUES (?1, ?2)",
            params![block, page],
        )?;
    }
    index_block_links(tx, block, content)
}

/// Writes the index rows for the block and file references in one block,
/// which has none yet. What a reference points at may not exist, so there
/// is nothing to look up.
fn index_block_links(tx: &Transaction, block: Id, content: &str) -> Result<()> {
    for link in block_refs(content) {
        tx.prepare_cached("INSERT OR IGNORE INTO block_link (block_id, target) VALUES (?1, ?2)")?
            .execute(params![block, link.id.as_bytes()])?;
    }
    for file in file_refs(content) {
        tx.prepare_cached(
            "INSERT OR IGNORE INTO block_file (block_id, file_uuid) VALUES (?1, ?2)",
        )?
        .execute(params![block, file.id.as_bytes()])?;
    }
    Ok(())
}

/// Removes each candidate page that has neither content nor references,
/// except the open page (docs/concepts.md, "When a page exists").
fn sweep(
    tx: &Transaction,
    candidates: &BTreeSet<Id>,
    open: Option<&str>,
    out: &mut Outcome,
) -> Result<()> {
    for page in candidates {
        let (name, is_journal, alive): (String, bool, bool) = tx.query_row(
            "SELECT name, is_journal,
                    EXISTS (SELECT 1 FROM block WHERE page_id = ?1 AND content != '')
                    OR EXISTS (SELECT 1 FROM block_ref WHERE page_id = ?1)
             FROM page WHERE id = ?1",
            [page],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        if alive || open.is_some_and(|open| name_key(open) == name_key(&name)) {
            continue;
        }
        // Only empty blocks can remain, and those reference nothing.
        tx.execute("DELETE FROM block WHERE page_id = ?1", [page])?;
        tx.execute("DELETE FROM page WHERE id = ?1", [page])?;
        out.created.retain(|created| *created != name);
        out.removed.push(PageInfo { name, is_journal });
    }
    Ok(())
}

/// Writes imported `pages`, and the `files` they point at, into the empty
/// graph `graph`.
fn fill(
    tx: &Transaction,
    graph: GraphInfo,
    pages: &[(String, Vec<Block>)],
    files: &[NewFile],
) -> Result<ImportOutcome> {
    import_files(tx, graph.id, files)?;
    let mut out = Outcome::default();
    let mut written = BTreeSet::new();
    let mut lost = BTreeSet::new();
    for (page_name, blocks) in pages {
        if !is_valid_name(page_name) {
            return Err(Error::InvalidName);
        }
        if blocks.is_empty() {
            continue;
        }
        let page = ensure_page(tx, graph.id, page_name)?.0;
        if !written.insert(page) {
            return Err(Error::InvalidName);
        }
        let mut plan = planned(&[], blocks, 0);
        for block in &mut plan {
            block.imported = true;
        }
        write_blocks(tx, graph.id, page, &[], &plan, &mut out, &mut lost)?;
    }
    // A page of only empty blocks that nothing references doesn't exist.
    sweep(tx, &written, None, &mut out)?;
    let count = |sql: &str| -> Result<usize> {
        let rows: i64 = tx.query_row(sql, [graph.id], |r| r.get(0))?;
        Ok(usize::try_from(rows).unwrap_or(0))
    };
    let pages = count("SELECT count(*) FROM page WHERE graph_id = ?1")?;
    let blocks = count(
        "SELECT count(*) FROM block b JOIN page p ON p.id = b.page_id WHERE p.graph_id = ?1",
    )?;
    Ok(ImportOutcome {
        graph,
        pages,
        blocks,
        files: files.len(),
    })
}
