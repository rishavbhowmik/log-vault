//! Text search over every block of a graph, through the search index.

use std::fmt::Write;

use rusqlite::types::Value;

use crate::{Db, Id, PageInfo, Result};

/// The fewest characters the index can look up (it stores 3-letter pieces).
pub const MIN_SEARCH_CHARS: usize = 3;

/// A block that matched a search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextHit {
    pub block: Id,
    /// The page the block is on.
    pub page: PageInfo,
    pub content: String,
}

impl Db {
    /// Up to `limit` names of non-journal pages that contain every word of
    /// `text`, in any order, whatever the case (of English letters). Best
    /// first: the name is the text, then starts with it, then holds it as
    /// typed, then holds its words apart; shorter names first.
    ///
    /// # Errors
    /// Database errors.
    pub fn find_pages(&self, graph: Id, text: &str, limit: usize) -> Result<Vec<String>> {
        let mut values = vec![
            Value::Integer(graph),
            Value::Text(text.to_string()),
            Value::Integer(i64::try_from(limit).unwrap_or(i64::MAX)),
        ];
        let mut words = String::new();
        for word in text.split_whitespace() {
            values.push(Value::Text(word.to_string()));
            write!(
                words,
                " AND instr(lower(name), lower(?{})) > 0",
                values.len()
            )
            .ok();
        }
        if words.is_empty() {
            return Ok(Vec::new());
        }
        let sql = format!(
            "SELECT name FROM page
             WHERE graph_id = ?1 AND NOT is_journal{words}
             ORDER BY lower(name) = lower(?2) DESC, instr(lower(name), lower(?2)) = 1 DESC,
                      instr(lower(name), lower(?2)) > 0 DESC, length(name), name
             LIMIT ?3"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let names = stmt.query_map(rusqlite::params_from_iter(values), |r| r.get(0))?;
        Ok(names.collect::<rusqlite::Result<_>>()?)
    }

    /// Every journal of the graph that has text, newest first.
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

    /// Up to `limit` blocks of the graph whose text contains every word,
    /// whatever the case. Blocks that hold `phrase` (the words as typed)
    /// come first, then the best matches; ties go to journals, newest
    /// first, then to pages, A→Z.
    ///
    /// At least one word must have [`MIN_SEARCH_CHARS`] characters: the
    /// index finds those, and shorter words then narrow the result.
    /// Without one, nothing is found.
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
        let long = |word: &str| word.chars().count() >= MIN_SEARCH_CHARS;
        // Quoted, so nothing typed is read as search syntax.
        let indexed: Vec<String> = words
            .iter()
            .filter(|word| long(word))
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
        let mut short = String::new();
        for word in words.iter().filter(|word| !long(word)) {
            values.push(Value::Text((*word).to_string()));
            write!(
                short,
                " AND instr(lower(b.content), lower(?{})) > 0",
                values.len()
            )
            .ok();
        }
        let sql = format!(
            "SELECT b.id, b.content, p.name, p.is_journal
             FROM block_text JOIN block b ON b.id = block_text.rowid
             JOIN page p ON p.id = b.page_id
             WHERE block_text MATCH ?1 AND p.graph_id = ?2{short}
             ORDER BY instr(lower(b.content), lower(?3)) > 0 DESC, bm25(block_text),
                      p.is_journal DESC, CASE WHEN p.is_journal THEN p.name END DESC,
                      p.name, b.id
             LIMIT ?4"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let hits = stmt.query_map(rusqlite::params_from_iter(values), |r| {
            Ok(TextHit {
                block: r.get(0)?,
                content: r.get(1)?,
                page: PageInfo {
                    name: r.get(2)?,
                    is_journal: r.get(3)?,
                },
            })
        })?;
        Ok(hits.collect::<rusqlite::Result<_>>()?)
    }
}

#[cfg(test)]
mod tests {
    use lv_core::parse;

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
}
