//! Text search over every block of a graph, through the search index.

use std::collections::HashSet;
use std::fmt::Write;

use rusqlite::types::Value;

use lv_core::{STATES, Uuid, file_refs, name_key, state_index};

use crate::{Db, Id, PageInfo, Result};

/// The fewest characters the index can look up (it stores 3-letter pieces).
pub const MIN_SEARCH_CHARS: usize = 3;

/// A block that matched a search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextHit {
    pub block: Uuid,
    /// The page the block is on.
    pub page: PageInfo,
    /// Its text, to show: see [`Db::text_to_read`].
    pub content: String,
    /// The files its text points at, each once, with their names. A file that
    /// is gone is left out.
    pub files: Vec<(Uuid, String)>,
}

/// Blocks to choose from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BlockOffers {
    pub blocks: Vec<TextHit>,
    /// Only the hottest blocks were looked at, not every block of the graph.
    pub only_hot: bool,
}

/// How many of the most linked blocks, and how many of the blocks edited
/// last, can be hot. No other block is looked at.
const HOT: usize = 500;

/// What a block's last edit, or the day a file was added, adds to its heat: up to so many days ago, this
/// much. The first that fits counts.
pub(crate) const FRESHNESS: [(u32, u32); 3] = [(1, 3), (7, 2), (30, 1)];

/// Whether the index can look up `word`.
fn is_indexed(word: &str) -> bool {
    word.chars().count() >= MIN_SEARCH_CHARS
}

impl Db {
    /// Up to `limit` names of non-journal pages that contain every word of
    /// `text`, in any order, whatever the case. Best
    /// first: the name is the text, then starts with it, then holds it as
    /// typed, then holds its words apart; shorter names first.
    ///
    /// # Errors
    /// Database errors.
    pub fn find_pages(&self, graph: Id, text: &str, limit: usize) -> Result<Vec<String>> {
        let mut values = vec![
            Value::Integer(graph),
            Value::Text(name_key(text)),
            Value::Integer(i64::try_from(limit).unwrap_or(i64::MAX)),
        ];
        // Keys are compared, so case is ignored the way it is for names.
        let mut words = String::new();
        for word in text.split_whitespace() {
            values.push(Value::Text(name_key(word)));
            write!(words, " AND instr(name_key, ?{}) > 0", values.len()).ok();
        }
        if words.is_empty() {
            return Ok(Vec::new());
        }
        let sql = format!(
            "SELECT name FROM page
             WHERE graph_id = ?1 AND NOT is_journal{words}
             ORDER BY name_key = ?2 DESC, instr(name_key, ?2) = 1 DESC,
                      instr(name_key, ?2) > 0 DESC, length(name), name_key
             LIMIT ?3"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let names = stmt.query_map(rusqlite::params_from_iter(values), |r| r.get(0))?;
        Ok(names.collect::<rusqlite::Result<_>>()?)
    }

    /// Every journal of the graph that has a block, newest first.
    ///
    /// # Errors
    /// Database errors.
    pub fn written_journals(&self, graph: Id) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT name FROM page p WHERE graph_id = ?1 AND is_journal
             AND EXISTS (SELECT 1 FROM block WHERE page_id = p.id)
             ORDER BY name DESC",
        )?;
        let names = stmt.query_map([graph], |r| r.get(0))?;
        Ok(names.collect::<rusqlite::Result<_>>()?)
    }

    /// Up to `limit` pages that were written in or linked to last, the latest
    /// first. Only the [`HOT`] blocks edited last are looked at. Journals and
    /// the task states are left out.
    ///
    /// # Errors
    /// Database errors.
    pub fn recent_pages(&self, graph: Id, limit: usize) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare(&format!(
            "WITH late AS (
                 SELECT b.id, b.page_id, b.edited
                 FROM block b CROSS JOIN page p ON p.id = b.page_id
                 WHERE b.edited IS NOT NULL AND p.graph_id = ?1
                 ORDER BY b.edited DESC LIMIT {HOT}
             ),
             named AS (
                 SELECT page_id, edited FROM late
                 UNION ALL
                 SELECT r.page_id, l.edited FROM late l JOIN block_ref r ON r.block_id = l.id
             )
             SELECT p.name FROM named n JOIN page p ON p.id = n.page_id
             WHERE NOT p.is_journal
             GROUP BY p.id ORDER BY max(n.edited) DESC, p.name_key LIMIT ?2"
        ))?;
        // The states are taken out below, so ask for as many more.
        let most = i64::try_from(limit + STATES.len()).unwrap_or(i64::MAX);
        let names = stmt.query_map([graph, most], |r| r.get(0))?;
        let mut names = names.collect::<rusqlite::Result<Vec<String>>>()?;
        names.retain(|name| state_index(name).is_none());
        names.truncate(limit);
        Ok(names)
    }

    /// Up to `limit` blocks of the graph whose text contains every word,
    /// whatever the case. Blocks that hold `phrase` (the words as typed)
    /// come first, then the best matches; ties go to journals, newest
    /// first, then to pages, A→Z.
    ///
    /// At least one word must have [`MIN_SEARCH_CHARS`] characters: the
    /// index finds those, and shorter words then narrow the result.
    /// Without one, nothing is found.
    ///
    /// Before them come the blocks that hold a file whose name has every word.
    ///
    /// # Errors
    /// Database errors.
    pub fn search_text(
        &self,
        graph: Id,
        words: &[&str],
        phrase: &str,
        limit: usize,
    ) -> Result<Vec<TextHit>> {
        // Quoted, so nothing typed is read as search syntax.
        let indexed: Vec<String> = words
            .iter()
            .filter(|word| is_indexed(word))
            .map(|word| format!("\"{}\"", word.replace('"', "\"\"")))
            .collect();
        if indexed.is_empty() {
            return Ok(Vec::new());
        }
        let mut values = vec![
            Value::Text(indexed.join(" AND ")),
            Value::Integer(graph),
            Value::Text(phrase.to_string()),
            Value::Integer(i64::try_from(limit).unwrap_or(i64::MAX)),
        ];
        let short = words.iter().filter(|word| !is_indexed(word));
        let short = holds_words("b.content", short, &mut values);
        let in_text = self.text_hits(graph, &text_query(&short), values)?;

        let mut values = vec![
            Value::Integer(graph),
            Value::Integer(i64::try_from(limit).unwrap_or(i64::MAX)),
        ];
        let holds = holds_words("f.name", words.iter(), &mut values);
        let mut hits = self.text_hits(graph, &file_query(&holds), values)?;
        let first: HashSet<Uuid> = hits.iter().map(|hit| hit.block).collect();
        hits.extend(
            in_text
                .into_iter()
                .filter(|hit| !first.contains(&hit.block)),
        );
        hits.truncate(limit);
        Ok(hits)
    }

    /// Up to `limit` blocks to choose from for the words of `query`. With a
    /// word the index can look up, every block is searched. Without one it is
    /// the hottest blocks that contain every word, or all of them if nothing
    /// is typed.
    ///
    /// # Errors
    /// Database errors.
    pub fn offer_blocks(&self, graph: Id, query: &str, limit: usize) -> Result<BlockOffers> {
        let words: Vec<&str> = query.split_whitespace().collect();
        let only_hot = !words.iter().any(|word| is_indexed(word));
        let blocks = if only_hot {
            let mut values = vec![
                Value::Integer(graph),
                Value::Integer(i64::try_from(limit).unwrap_or(i64::MAX)),
            ];
            let holds = holds_words("b.content", words.iter(), &mut values);
            self.text_hits(graph, &hot_query(&holds), values)?
        } else {
            self.search_text(graph, &words, query, limit)?
        };
        Ok(BlockOffers { blocks, only_hot })
    }

    fn text_hits(&self, graph: Id, sql: &str, values: Vec<Value>) -> Result<Vec<TextHit>> {
        let mut stmt = self.conn.prepare(sql)?;
        let hits = stmt.query_map(rusqlite::params_from_iter(values), |r| {
            Ok(TextHit {
                block: Uuid::from_bytes(r.get(0)?),
                content: r.get(1)?,
                page: PageInfo {
                    name: r.get(2)?,
                    is_journal: r.get(3)?,
                },
                files: Vec::new(),
            })
        })?;
        let mut hits = hits.collect::<rusqlite::Result<Vec<TextHit>>>()?;
        for hit in &mut hits {
            let files: Vec<Uuid> = file_refs(&hit.content).iter().map(|f| f.id).collect();
            let mut names = self.file_names(graph, files.iter().copied())?;
            // Taken out of the names, so each file comes once.
            hit.files = files
                .into_iter()
                .filter_map(|id| names.remove_entry(&id))
                .collect();
            hit.content = self.text_to_read(graph, std::mem::take(&mut hit.content))?;
        }
        Ok(hits)
    }
}

/// The conditions that `column` holds each of `words`, by plain comparison.
/// The words are added to `values`.
fn holds_words<'a>(
    column: &str,
    words: impl Iterator<Item = &'a &'a str>,
    values: &mut Vec<Value>,
) -> String {
    let mut sql = String::new();
    for word in words {
        values.push(Value::Text((*word).to_string()));
        let number = values.len();
        write!(sql, " AND instr(lower({column}), lower(?{number})) > 0").ok();
    }
    sql
}

/// The query for the hottest blocks. `holds` has more conditions.
///
/// Heat is the number of blocks that point at the block, plus its freshness.
/// A block without any is left out. At most [`HOT`] blocks come from each
/// side, each through its index, so not every block is read. `CROSS JOIN`
/// fixes the order, as in [`text_query`].
///
/// The links are counted without looking up the graph of each one, which
/// would take most of the time. It matters only if one export is in two
/// graphs: then a block has the links of both.
fn hot_query(holds: &str) -> String {
    let mut freshness = String::new();
    for (days, heat) in FRESHNESS {
        write!(
            freshness,
            " WHEN b.edited > unixepoch() - {days} * 86400 THEN {heat}"
        )
        .ok();
    }
    format!(
        "WITH linked (uuid, links) AS MATERIALIZED (
             SELECT target, count(*) FROM block_link GROUP BY target
         ),
         hot (id) AS (
             SELECT id FROM (
                 SELECT b.id FROM linked l CROSS JOIN block b ON b.uuid = l.uuid
                 CROSS JOIN page p ON p.id = b.page_id
                 WHERE p.graph_id = ?1 ORDER BY l.links DESC LIMIT {HOT}
             )
             UNION
             SELECT id FROM (
                 SELECT b.id FROM block b CROSS JOIN page p ON p.id = b.page_id
                 WHERE b.edited IS NOT NULL AND p.graph_id = ?1
                 ORDER BY b.edited DESC LIMIT {HOT}
             )
         ),
         warm AS (
             SELECT b.uuid, b.content, p.name, p.is_journal, b.edited, b.id,
                    coalesce(l.links, 0) + CASE{freshness} ELSE 0 END AS heat
             FROM hot CROSS JOIN block b ON b.id = hot.id
             CROSS JOIN page p ON p.id = b.page_id
             LEFT JOIN linked l ON l.uuid = b.uuid
             WHERE p.graph_id = ?1 AND b.content != ''{holds}
         )
         SELECT uuid, content, name, is_journal FROM warm WHERE heat > 0
         ORDER BY heat DESC, edited DESC, id DESC LIMIT ?2"
    )
}

/// The query for blocks by their text. `short` holds more conditions.
///
/// `CROSS JOIN` makes `SQLite` read the tables in the order written: first
/// the search index, then only the blocks it found. Left to choose, it goes
/// through every block of the graph and asks the index about each one.
fn text_query(short: &str) -> String {
    format!(
        "SELECT b.uuid, b.content, p.name, p.is_journal
         FROM block_text CROSS JOIN block b ON b.id = block_text.rowid
         CROSS JOIN page p ON p.id = b.page_id
         WHERE block_text MATCH ?1 AND p.graph_id = ?2{short}
         ORDER BY instr(lower(b.content), lower(?3)) > 0 DESC, bm25(block_text),
                  p.is_journal DESC, CASE WHEN p.is_journal THEN p.name END DESC,
                  p.name, b.id
         LIMIT ?4"
    )
}

/// The query for blocks by the names of the files in them, the file added
/// last first. `holds` has the conditions on the name.
fn file_query(holds: &str) -> String {
    format!(
        "SELECT b.uuid, b.content, p.name, p.is_journal
         FROM file f CROSS JOIN block_file l ON l.file_uuid = f.uuid
         CROSS JOIN block b ON b.id = l.block_id
         CROSS JOIN page p ON p.id = b.page_id
         WHERE f.graph_id = ?1 AND p.graph_id = ?1{holds}
         GROUP BY b.id ORDER BY max(f.id) DESC, b.id LIMIT ?2"
    )
}

#[cfg(test)]
mod tests {
    use lv_core::{Block, parse};

    use super::*;

    fn found(db: &Db, graph: Id, query: &str) -> Vec<String> {
        let words: Vec<&str> = query.split_whitespace().collect();
        let hits = db.search_text(graph, &words, query, 10).unwrap();
        hits.into_iter().map(|hit| hit.content).collect()
    }

    #[test]
    fn text_is_found_and_the_index_follows_every_write() {
        let path = std::env::temp_dir().join(format!("lv-search-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut db = Db::create(&path, "correct horse", "Personal").unwrap();
        let graph = db.last_graph().unwrap().id;
        let save = |db: &mut Db, page: &str, text: &str| {
            db.save_page(graph, page, &parse(text), None).unwrap();
        };
        save(
            &mut db,
            "2026-12-06",
            "- Morning COFFEE with Alice\n- tea at 5",
        );
        save(
            &mut db,
            "Groceries",
            "- coffee, oat milk\n- a coffee morning",
        );

        // Any part of a word, whatever the case. The words as typed come first.
        assert_eq!(
            found(&db, graph, "ffee morn"),
            ["a coffee morning", "Morning COFFEE with Alice"]
        );
        // A short word narrows what the long ones found; alone it finds nothing.
        assert_eq!(found(&db, graph, "tea 5"), ["tea at 5"]);
        assert_eq!(found(&db, graph, "at 5"), Vec::<String>::new());
        // The index is read first, not once for every block of the graph.
        let plan = format!("EXPLAIN QUERY PLAN {}", text_query(""));
        let first: String = db
            .conn
            .query_row(&plan, ("\"tea\"", graph, "tea", 1), |r| r.get(3))
            .unwrap();
        assert!(first.starts_with("SCAN block_text"), "{first}");
        // Typed text is never search syntax.
        assert_eq!(found(&db, graph, "\"coffee* OR"), Vec::<String>::new());
        // Page names: the name itself, then names that start with it, then the rest.
        save(
            &mut db,
            "Tea",
            "- [[Teapot]] and [[Green tea]] and [[2026-12-01]]",
        );
        assert_eq!(
            db.find_pages(graph, "TEA", 9).unwrap(),
            ["Tea", "Teapot", "Green tea"]
        );
        assert_eq!(db.find_pages(graph, "tea", 2).unwrap(), ["Tea", "Teapot"]);
        // Any word of a name finds it, and words in any order.
        save(&mut db, "Shopping", "- [[Orders from amazon]]");
        for query in ["amazon", "AMAZON orders", "from ord"] {
            let found = db.find_pages(graph, query, 9).unwrap();
            assert_eq!(found, ["Orders from amazon"], "{query}");
        }
        // Only journals with text: the referenced day has none.
        assert_eq!(db.written_journals(graph).unwrap(), ["2026-12-06"]);
        // Other graphs are not searched.
        let other = db.create_graph("Work").unwrap().id;
        assert_eq!(found(&db, other, "coffee"), Vec::<String>::new());

        // Edits and deletes reach the index with the save.
        save(&mut db, "Groceries", "- cocoa, oat milk");
        assert_eq!(found(&db, graph, "coffee"), ["Morning COFFEE with Alice"]);
        assert_eq!(found(&db, graph, "cocoa"), ["cocoa, oat milk"]);

        // The index agrees with the text of every block (FTS5's own check).
        db.conn
            .execute(
                "INSERT INTO block_text (block_text, rank) VALUES ('integrity-check', 1)",
                [],
            )
            .unwrap();
        drop(db);
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn recent_pages_were_written_in_or_linked_to_last() {
        let path = std::env::temp_dir().join(format!("lv-recent-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut db = Db::create(&path, "correct horse", "Personal").unwrap();
        let graph = db.last_graph().unwrap().id;
        let texts = [
            ("Balance", "- one leg", 9),
            ("Tree pose", "- both sides", 3),
            ("2026-11-03", "- TODO try [[Mountain pose]]", 1),
        ];
        for (page, text, age) in texts {
            db.save_page(graph, page, &parse(text), None).unwrap();
            let sql = "UPDATE block SET edited = edited - ?1
                       WHERE page_id = (SELECT id FROM page WHERE name = ?2)";
            db.conn.execute(sql, (age, page)).unwrap();
        }
        // Neither the journal nor the task state it links to.
        let recent = db.recent_pages(graph, 9).unwrap();
        assert_eq!(recent, ["Mountain pose", "Tree pose", "Balance"]);
        assert_eq!(db.recent_pages(graph, 1).unwrap(), ["Mountain pose"]);
        let work = db.create_graph("Work").unwrap();
        assert_eq!(db.recent_pages(work.id, 9).unwrap(), [""; 0]);
        drop(db);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn the_hottest_blocks_are_offered() {
        let path = std::env::temp_dir().join(format!("lv-heat-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut db = Db::create(&path, "correct horse", "Personal").unwrap();
        let graph = db.last_graph().unwrap().id;
        let blocks = |text: &str| -> Vec<Block> {
            let mut blocks = parse(text);
            for block in &mut blocks {
                block.id = Some(crate::new_block_id());
            }
            blocks
        };
        let offered = |db: &Db, graph: Id, query: &str| -> Vec<String> {
            let offers = db.offer_blocks(graph, query, 9).unwrap();
            assert!(offers.only_hot, "{query}");
            offers.blocks.into_iter().map(|hit| hit.content).collect()
        };
        let edited = |db: &Db, text: &str| -> Option<i64> {
            let sql = "SELECT unixepoch() - edited FROM block WHERE content = ?1";
            db.conn.query_row(sql, [text], |r| r.get(0)).unwrap()
        };

        // An import is not an edit. Without links nothing in it is hot.
        let work = db.create_graph("Work").unwrap();
        let pages = [("Plan".to_string(), blocks("- plan a\n- plan b"))];
        db.import_into(work.id, &pages, &[]).unwrap();
        assert_eq!(edited(&db, "plan a"), None);
        assert_eq!(offered(&db, work.id, ""), [""; 0]);

        let ages = [
            ("now", 0),
            ("days", 3),
            ("weeks", 20),
            ("old", 90),
            ("loved", 90),
        ];
        let names: Vec<&str> = ages.iter().map(|(name, _)| *name).collect();
        let mut page = blocks(&format!("- {}\n-\n- end", names.join("\n- ")));
        db.save_page(graph, "A", &page, None).unwrap();
        assert!(edited(&db, "now").is_some_and(|age| age < 60));
        // `loved` has four links. Two in one block count once.
        let loved = lv_core::block_ref_text(page[4].id.unwrap());
        let gone = lv_core::block_ref_text(crate::new_block_id());
        let links = format!("- {loved} {loved}\n- {loved}\n- {loved}\n- {loved} {gone}");
        db.save_page(graph, "Links", &parse(&links), None).unwrap();
        let sql = "SELECT count(*) FROM block_link WHERE target = ?1";
        let id = page[4].id.unwrap();
        let count: i64 = db
            .conn
            .query_row(sql, [id.as_bytes()], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 4);
        db.conn
            .execute("UPDATE block SET edited = unixepoch() - 90 * 86400", [])
            .unwrap();
        for (name, days) in ages {
            let sql = "UPDATE block SET edited = unixepoch() - ?2 * 86400 WHERE content = ?1";
            db.conn.execute(sql, (name, days)).unwrap();
        }
        // Links 4, then freshness 3, 2 and 1. No heat, no offer: `old`,
        // `end`, the empty block, and the blocks with the links.
        assert_eq!(offered(&db, graph, ""), ["loved", "now", "days", "weeks"]);
        assert_eq!(offered(&db, graph, "s"), ["days", "weeks"]);
        assert_eq!(offered(&db, graph, "O w"), ["now"]);
        assert_eq!(offered(&db, graph, "ol"), [""; 0]);
        // With a longer word, every block is searched.
        let all = db.offer_blocks(graph, "o old", 9).unwrap();
        assert_eq!((all.blocks.len(), all.only_hot), (1, false));

        // Another place, and a rename, are no edits. New text is.
        page.swap(0, 3);
        page[1].content = "days!".into();
        page[2].content = "[[A]] weeks".into();
        db.save_page(graph, "A", &page, None).unwrap();
        assert!(edited(&db, "old").is_some_and(|age| age > 80 * 86400));
        assert!(edited(&db, "days!").is_some_and(|age| age < 60));
        db.conn
            .execute("UPDATE block SET edited = unixepoch() - 90 * 86400", [])
            .unwrap();
        db.rename_page(graph, "A", "B", false, None).unwrap();
        assert!(edited(&db, "[[B]] weeks").is_some_and(|age| age > 80 * 86400));

        // The size of the graph doesn't matter: blocks are read by an index.
        let mut stmt = db
            .conn
            .prepare(&format!("EXPLAIN QUERY PLAN {}", hot_query("")))
            .unwrap();
        let plan = stmt.query_map((graph, 9), |r| r.get::<_, String>(3));
        let plan: Vec<String> = plan.unwrap().map(|step| step.unwrap()).collect();
        assert!(plan.iter().any(|s| s.contains("block_edited")), "{plan:#?}");
        assert!(!plan.iter().any(|s| s == "SCAN b"), "{plan:#?}");
        drop(stmt);
        drop(db);
        std::fs::remove_file(&path).unwrap();
    }
}
