//! Verifies the integrity rules from scratch (docs/concepts.md, "Integrity:
//! the rules that must always hold"). Used by tests and debug builds.

use std::collections::{BTreeSet, HashMap, HashSet};

use lv_core::{
    Uuid, block_refs, extract_refs, file_refs, is_journal_name, is_valid_name, name_key,
};

use crate::{Db, Id, load_blocks};

impl Db {
    /// Checks every integrity rule but "one transaction" for a graph, by
    /// re-reading everything. `open` is the page the editor has open: it may
    /// be empty and unreferenced.
    ///
    /// # Errors
    /// A description of the first violation found.
    pub fn check_integrity(&self, graph: Id, open: Option<&str>) -> Result<(), String> {
        self.check(graph, open).map_err(|e| e.to_string())?
    }

    #[allow(clippy::too_many_lines)]
    fn check(&self, graph: Id, open: Option<&str>) -> crate::Result<Result<(), String>> {
        let conn = &self.conn;

        // No orphans: no dangling ids anywhere, nothing crossing graphs.
        if conn.prepare("PRAGMA foreign_key_check")?.exists([])? {
            return Ok(Err("a row points to something that doesn't exist".into()));
        }
        let crossing: bool = conn.query_row(
            "SELECT EXISTS (
                 SELECT 1 FROM block_ref r
                 JOIN block b ON b.id = r.block_id
                 JOIN page source ON source.id = b.page_id
                 JOIN page target ON target.id = r.page_id
                 WHERE source.graph_id != target.graph_id)",
            [],
            |r| r.get(0),
        )?;
        if crossing {
            return Ok(Err("a reference crosses graphs".into()));
        }

        if let Some(problem) = self.check_files(graph)? {
            return Ok(Err(problem));
        }

        let pages: Vec<(Id, String, bool, String)> = conn
            .prepare("SELECT id, name, is_journal, name_key FROM page WHERE graph_id = ?1")?
            .query_map([graph], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        // By key: a link finds its page whatever the case.
        let page_ids: HashMap<&str, Id> = pages
            .iter()
            .map(|(id, _, _, key)| (key.as_str(), *id))
            .collect();
        let open = open.map(name_key);
        let mut ids: HashSet<Uuid> = HashSet::new();

        for (page, name, is_journal, key) in &pages {
            if !is_valid_name(name)
                || *is_journal != is_journal_name(name)
                || *key != name_key(name)
            {
                return Ok(Err(format!(
                    "page \"{name}\" has a bad name, key or journal flag"
                )));
            }

            // A sound tree. Every row must be reachable from the top
            // (so no cycles, and parents are in the same page), and sibling
            // positions must be unique.
            let blocks = load_blocks(conn, *page)?;
            let rows: i64 = conn.query_row(
                "SELECT count(*) FROM block WHERE page_id = ?1",
                [page],
                |r| r.get(0),
            )?;
            if i64::try_from(blocks.len()) != Ok(rows) {
                return Ok(Err(format!("page \"{name}\" has blocks outside its tree")));
            }
            let mut seen = HashSet::new();
            if !blocks.iter().all(|b| seen.insert((b.parent, b.position))) {
                return Ok(Err(format!(
                    "page \"{name}\" has two siblings at one position"
                )));
            }

            // The index equals what the text says, and every referenced
            // name has a page.
            for block in &blocks {
                // One id, one block.
                if !ids.insert(block.uuid) {
                    return Ok(Err(format!("two blocks have the id {}", block.uuid)));
                }
                // The index of block and file references equals what the
                // text says.
                let blocks = block_refs(&block.content).iter().map(|r| r.id).collect();
                let files = file_refs(&block.content).iter().map(|r| r.id).collect();
                let written: [(&str, BTreeSet<Uuid>); 2] = [
                    ("SELECT target FROM block_link WHERE block_id = ?1", blocks),
                    (
                        "SELECT file_uuid FROM block_file WHERE block_id = ?1",
                        files,
                    ),
                ];
                for (indexed, written) in written {
                    let indexed: BTreeSet<Uuid> = conn
                        .prepare_cached(indexed)?
                        .query_map([block.id], |r| r.get(0).map(Uuid::from_bytes))?
                        .collect::<rusqlite::Result<_>>()?;
                    if indexed != written {
                        return Ok(Err(format!(
                            "the (( )) references of block {} of \"{name}\" are out of date",
                            block.id
                        )));
                    }
                }

                let mut expected = BTreeSet::new();
                for target in extract_refs(&block.content) {
                    match page_ids.get(name_key(&target).as_str()) {
                        Some(id) => expected.insert(*id),
                        None => {
                            return Ok(Err(format!("[[{target}]] is referenced but has no page")));
                        }
                    };
                }
                let indexed: BTreeSet<Id> = conn
                    .prepare_cached("SELECT page_id FROM block_ref WHERE block_id = ?1")?
                    .query_map([block.id], |r| r.get(0))?
                    .collect::<rusqlite::Result<_>>()?;
                if indexed != expected {
                    return Ok(Err(format!(
                        "index is stale for block {} of \"{name}\"",
                        block.id
                    )));
                }
            }

            // A page exists only with content or references (or open in
            // the editor).
            let has_content = blocks.iter().any(|b| !b.content.is_empty());
            let referenced: bool = conn.query_row(
                "SELECT EXISTS (SELECT 1 FROM block_ref WHERE page_id = ?1)",
                [page],
                |r| r.get(0),
            )?;
            if !has_content && !referenced && open.as_ref() != Some(key) {
                return Ok(Err(format!(
                    "page \"{name}\" has no content and no references"
                )));
            }
        }
        Ok(Ok(()))
    }
}
