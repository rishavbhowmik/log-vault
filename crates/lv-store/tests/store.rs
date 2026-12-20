//! Storage behaviour: the integrity rules (docs/concepts.md, "Integrity: the
//! rules that must always hold") and regression scenarios.
//! `Db` re-checks integrity after every write in debug builds, so every test
//! here also proves the rules held at each step.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use lv_core::{Block, parse};
use lv_store::{Db, Error, Id, Outcome, StoredBlock};
use proptest::prelude::*;

const PASSWORD: &str = "correct horse";

/// A database file in the temp dir, deleted on drop.
struct TempDb {
    path: PathBuf,
    db: Db,
    graph: Id,
}

impl TempDb {
    fn new() -> Self {
        static N: AtomicUsize = AtomicUsize::new(0);
        let name = format!(
            "lv-test-{}-{}.db",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        );
        let path = std::env::temp_dir().join(name);
        let _ = std::fs::remove_file(&path);
        let db = Db::create(&path, PASSWORD, "Personal").unwrap();
        let graph = db.last_graph().unwrap().id;
        Self { path, db, graph }
    }

    fn save(&mut self, page: &str, text: &str) -> Outcome {
        self.db
            .save_page(self.graph, page, &parse(text), None)
            .unwrap()
    }

    fn blocks(&self, page: &str) -> Vec<StoredBlock> {
        self.db.load_page(self.graph, page).unwrap().blocks
    }

    fn ids(&self, page: &str) -> Vec<Id> {
        self.blocks(page).iter().map(|b| b.id).collect()
    }

    fn text(&self, page: &str) -> String {
        let blocks: Vec<Block> = self
            .blocks(page)
            .into_iter()
            .map(|b| Block {
                depth: b.depth,
                content: b.content,
            })
            .collect();
        lv_core::render(&blocks)
    }

    fn page_names(&self) -> Vec<String> {
        self.db
            .pages(self.graph)
            .unwrap()
            .into_iter()
            .map(|p| p.name)
            .collect()
    }
}

impl Drop for TempDb {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

#[test]
fn create_open_and_encryption() {
    let mut t = TempDb::new();
    t.save("2026-12-06", "- met alice at the cafe");
    let work = t.db.create_graph("Work").unwrap();
    t.db.set_last_graph(work.id).unwrap();
    assert!(matches!(t.db.create_graph("Work"), Err(Error::NameTaken)));
    assert!(matches!(t.db.create_graph("  "), Err(Error::EmptyName)));
    assert!(matches!(
        t.db.rename_graph(work.id, "Personal"),
        Err(Error::NameTaken)
    ));
    t.db.rename_graph(work.id, " Office ").unwrap();

    // Only the owner can read the file.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&t.path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    // Nothing readable on disk.
    let raw = std::fs::read(&t.path).unwrap();
    assert!(!raw.starts_with(b"SQLite format 3"));
    assert!(!raw.windows(5).any(|w| w == b"alice"));

    // Never overwrite; the folder must exist; wrong password and non-databases are refused.
    assert!(matches!(
        Db::create(&t.path, PASSWORD, "X"),
        Err(Error::Exists)
    ));
    assert!(matches!(
        Db::create(&t.path.join("missing/x.db"), PASSWORD, "X"),
        Err(Error::NoFolder)
    ));
    assert!(matches!(
        Db::open(&t.path, "wrong password"),
        Err(Error::Unlock)
    ));
    assert!(matches!(
        Db::open(&t.path.with_extension("nope"), PASSWORD),
        Err(Error::Unlock)
    ));

    // Reopening finds the data and the last graph used, under its new name.
    let reopened = Db::open(&t.path, PASSWORD).unwrap();
    let last = reopened.last_graph().unwrap();
    assert_eq!((last.id, last.name.as_str()), (work.id, "Office"));
    assert_eq!(
        reopened.load_page(t.graph, "2026-12-06").unwrap().blocks[0].content,
        "met alice at the cafe"
    );
    // Graphs are separate worlds.
    assert_eq!(reopened.pages(work.id).unwrap(), Vec::new());
}

#[test]
fn saving_writes_only_what_changed() {
    let mut t = TempDb::new();
    let lines: Vec<String> = (0..100).map(|i| format!("- line {i}")).collect();
    t.save("P", &lines.join("\n"));
    let before = t.ids("P");

    // Edit one block in a 100-block page: 1 row updated, ids unchanged.
    let mut edited = lines.clone();
    edited[40] = "- line forty".into();
    let out = t.save("P", &edited.join("\n"));
    assert_eq!((out.inserted, out.updated, out.deleted), (0, 1, 0));
    assert_eq!(t.ids("P"), before);

    // Saving the same text again writes nothing.
    assert_eq!(t.save("P", &edited.join("\n")), Outcome::default());

    // Insert in the middle: existing ids unchanged, 1 new row.
    edited.insert(50, "- new".into());
    let out = t.save("P", &edited.join("\n"));
    assert_eq!((out.inserted, out.deleted), (1, 0));
    let mut after = t.ids("P");
    after.remove(50);
    assert_eq!(after, before);

    // Indent a block under its sibling: same id, new parent.
    t.save("Q", "- a\n- b");
    let ids = t.ids("Q");
    t.save("Q", "- a\n  - b");
    assert_eq!(t.ids("Q"), ids);
    assert_eq!(t.blocks("Q")[1].parent, Some(ids[0]));

    // Two identical blocks, delete the first: one remains.
    t.save("R", "- todo\n- todo");
    t.save("R", "- todo");
    assert_eq!(t.text("R"), "- todo");

    // Ids are never handed out again, not even the highest one after it is deleted.
    t.save("T", "- a\n- b");
    let deleted = t.ids("T")[1];
    t.save("T", "- a");
    t.save("T", "- a\n- c");
    assert!(t.ids("T")[1] > deleted);

    // Saving twice in a row (typing during a save): the last text wins, nothing duplicated.
    t.save("S", "- one\n- two");
    t.save("S", "- one\n- two and more\n- three");
    assert_eq!(t.text("S"), "- one\n- two and more\n- three");
}

#[test]
fn pages_live_while_they_have_content_or_references() {
    let mut t = TempDb::new();

    // Opening an empty day stores nothing.
    assert_eq!(t.save("2026-12-03", ""), Outcome::default());
    assert_eq!(t.page_names(), Vec::<String>::new());

    // A reference creates the page.
    let out = t.save("2026-12-06", "- coffee with [[Alice]]");
    assert_eq!(out.created, ["Alice"]);
    assert_eq!(t.page_names(), ["2026-12-06", "Alice"]);

    // Removing the last reference removes an empty page, and says so.
    let out = t.save("2026-12-06", "- coffee");
    assert_eq!(
        out.removed
            .iter()
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>(),
        ["Alice"]
    );
    assert_eq!(t.page_names(), ["2026-12-06"]);

    // A page with its own content survives losing its references.
    t.save("2026-12-06", "- coffee with [[Alice]]");
    t.save("Alice", "- met at RustConf");
    assert_eq!(t.save("2026-12-06", "- coffee").removed, Vec::new());
    assert_eq!(t.page_names(), ["2026-12-06", "Alice"]);

    // Emptying a page removes it, unless it's the open page: then on leaving it.
    let g = t.graph;
    let out =
        t.db.save_page(g, "Alice", &parse("- "), Some("Alice"))
            .unwrap();
    assert_eq!(out.removed, Vec::new());
    assert_eq!(t.page_names(), ["2026-12-06", "Alice"]);
    assert_eq!(t.db.leave_page(g, "Alice").unwrap().unwrap().name, "Alice");
    assert_eq!(t.page_names(), ["2026-12-06"]);

    // A reference typed and corrected in one save never creates the typo page.
    assert_eq!(t.save("2026-12-06", "- [[Bob]]").created, ["Bob"]);
    let out = t.save("2026-12-06", "- [[Bobby]]");
    assert_eq!(
        (out.created, out.removed.len()),
        (vec!["Bobby".to_string()], 1)
    );

    // Code is not a reference; a date reference is a journal.
    t.save("2026-12-06", "- `[[Nope]]` but [[2026-01-01]]");
    assert_eq!(t.page_names(), ["2026-01-01", "2026-12-06"]);
    assert!(t.db.pages(g).unwrap()[0].is_journal);
}

#[test]
fn linked_references_edit_the_source_block() {
    let mut t = TempDb::new();
    let g = t.graph;
    t.save("2026-12-01", "- lunch with [[Alice]] and Bob");
    t.save(
        "2026-12-06",
        "- Morning\n  - coffee with [[Alice]]\n    - at [[Alice]]'s place\n- call mom",
    );
    t.save("Notes", "- [[Alice]] likes tea");
    t.save("Bob", "- [[Alice]] is my sister");
    t.save("Alice", "- about [[Alice]] herself");

    // Grouped by source: journals newest first, then pages. Top-most block only,
    // with its children. The page's own blocks are not listed.
    let view = t.db.load_page(g, "Alice").unwrap();
    let sources: Vec<&str> = view
        .linked
        .iter()
        .map(|group| group.source.name.as_str())
        .collect();
    assert_eq!(sources, ["2026-12-06", "2026-12-01", "Bob", "Notes"]);
    let coffee = &view.linked[0].refs;
    assert_eq!(coffee.len(), 1);
    assert_eq!(
        lv_core::render(&coffee[0].blocks),
        "- coffee with [[Alice]]\n  - at [[Alice]]'s place"
    );

    // Editing it writes only that block; the journal's other ids are unchanged.
    let journal_before = t.ids("2026-12-06");
    let (out, roots) =
        t.db.save_subtree(
            g,
            &[coffee[0].root],
            &parse("- tea with [[Alice]]\n  - at [[Alice]]'s place"),
            Some("Alice"),
        )
        .unwrap();
    assert_eq!((out.inserted, out.updated, out.deleted), (0, 1, 0));
    assert_eq!(roots, [coffee[0].root]);
    assert_eq!(t.ids("2026-12-06"), journal_before);
    assert_eq!(
        t.text("2026-12-06"),
        "- Morning\n  - tea with [[Alice]]\n    - at [[Alice]]'s place\n- call mom"
    );

    // Adding a sibling in the linked editor keeps it bound to both blocks.
    let (_, roots) =
        t.db.save_subtree(
            g,
            &roots,
            &parse("- tea with [[Alice]]\n- and [[Carol]]"),
            Some("Alice"),
        )
        .unwrap();
    assert_eq!(roots.len(), 2);
    assert_eq!(
        t.text("2026-12-06"),
        "- Morning\n  - tea with [[Alice]]\n  - and [[Carol]]\n- call mom"
    );

    // Deleting a parent block: children and their references go, and pages
    // nothing references any more are removed.
    let (out, roots) = t.db.save_subtree(g, &roots, &[], Some("Alice")).unwrap();
    assert_eq!(roots, Vec::new());
    assert_eq!(out.deleted, 2);
    assert_eq!(
        out.removed
            .iter()
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>(),
        ["Carol"]
    );
    assert_eq!(t.text("2026-12-06"), "- Morning\n- call mom");

    // A stale binding is refused, not guessed.
    assert!(matches!(
        t.db.save_subtree(g, &[coffee[0].root], &[], None),
        Err(Error::NotFound)
    ));
}

#[test]
fn rename_and_merge() {
    let mut t = TempDb::new();
    let g = t.graph;
    t.save(
        "2026-12-01",
        "- [[Alice]] and [[alice]]\n- no reference here",
    );
    t.save(
        "2026-12-06",
        "- `[[Alice]]` in code\n- real [[Alice]] #Alice",
    );
    t.save("Alice", "- own line");

    // Only blocks in the index for Alice are written. Case-sensitive. Code untouched.
    let out = t.db.rename_page(g, "Alice", "Alicia", false, None).unwrap();
    assert_eq!(out.updated, 2);
    assert_eq!(
        t.text("2026-12-01"),
        "- [[Alicia]] and [[alice]]\n- no reference here"
    );
    assert_eq!(
        t.text("2026-12-06"),
        "- `[[Alice]]` in code\n- real [[Alicia]] #Alicia"
    );
    assert_eq!(t.text("Alicia"), "- own line");
    assert_eq!(
        t.page_names(),
        ["2026-12-01", "2026-12-06", "Alicia", "alice"]
    );

    // Refused: journals, date names, bad names, missing pages, existing names without merge.
    assert!(matches!(
        t.db.rename_page(g, "2026-12-01", "X", false, None),
        Err(Error::JournalRename)
    ));
    assert!(matches!(
        t.db.rename_page(g, "Alicia", "2026-01-01", false, None),
        Err(Error::DateName)
    ));
    assert!(matches!(
        t.db.rename_page(g, "Alicia", "a]]b", false, None),
        Err(Error::InvalidName)
    ));
    assert!(matches!(
        t.db.rename_page(g, "Ghost", "X", false, None),
        Err(Error::NotFound)
    ));
    assert!(matches!(
        t.db.rename_page(g, "Alicia", "alice", false, None),
        Err(Error::MergeNeeded(_))
    ));

    // Merge: blocks keep their ids, move after the target's blocks; the old page is gone.
    t.save("alice", "- lower own");
    let moved = t.ids("Alicia");
    t.db.rename_page(g, "Alicia", "alice", true, None).unwrap();
    assert_eq!(t.text("alice"), "- lower own\n- own line");
    assert_eq!(t.ids("alice")[1..], moved);
    assert_eq!(
        t.text("2026-12-01"),
        "- [[alice]] and [[alice]]\n- no reference here"
    );
    assert_eq!(t.page_names(), ["2026-12-01", "2026-12-06", "alice"]);
}

// ---- Random edits: the integrity rules must hold after every step. ----

#[test]
fn import_writes_a_new_graph_or_nothing() {
    let pages = || {
        vec![
            (
                "2026-12-06".to_string(),
                parse("- met [[Alice]]\n  - about [[Rust]]\n- [[2026-12-05]] was yesterday"),
            ),
            ("Rust".to_string(), parse("- a language")),
            ("Unused".to_string(), parse("")),
            ("Blank".to_string(), parse("- ")),
        ]
    };
    let mut t = TempDb::new();
    t.save("Mine", "- untouched");

    let out = t.db.import_graph("logseq", &pages()).unwrap();
    assert_eq!(out.graph.name, "logseq");
    // Referenced pages exist; pages without text don't.
    let names: Vec<String> =
        t.db.pages(out.graph.id)
            .unwrap()
            .into_iter()
            .map(|p| p.name)
            .collect();
    assert_eq!(names, ["2026-12-05", "2026-12-06", "Alice", "Rust"]);
    assert_eq!((out.pages, out.blocks), (4, 4));
    t.db.check_integrity(out.graph.id, None).unwrap();

    // Stored as given, and saving a page as it is shown changes nothing.
    for (name, blocks) in pages().into_iter().take(3) {
        let stored = plain(&t.db.load_page(out.graph.id, &name).unwrap().blocks);
        assert_eq!(stored, blocks);
        let saved =
            t.db.save_page(out.graph.id, &name, &parse(&lv_core::render(&stored)), None);
        assert_eq!(saved.unwrap(), Outcome::default());
    }

    // A name in use is refused. An empty graph can be filled; one with pages can't.
    assert!(matches!(
        t.db.import_graph("logseq", &pages()),
        Err(Error::NameTaken)
    ));
    let empty = t.db.create_graph("Empty").unwrap();
    let filled = t.db.import_into(empty.id, &pages()).unwrap();
    assert_eq!((filled.graph, filled.pages), (empty, 4));
    assert!(matches!(
        t.db.import_into(t.graph, &pages()),
        Err(Error::NotEmpty)
    ));
    // Existing graphs are untouched.
    assert_eq!(t.page_names(), ["Mine"]);

    // A failure part-way leaves nothing behind.
    let mut bad = pages();
    bad.push(("a]]b".to_string(), parse("- x")));
    assert!(matches!(
        t.db.import_graph("bad", &bad),
        Err(Error::InvalidName)
    ));
    bad.pop();
    bad.push(("Rust".to_string(), parse("- twice")));
    assert!(matches!(
        t.db.import_graph("bad", &bad),
        Err(Error::InvalidName)
    ));
    let graphs: Vec<String> = t.db.graphs().unwrap().into_iter().map(|g| g.name).collect();
    assert_eq!(graphs, ["Empty", "Personal", "logseq"]);
}

#[derive(Debug, Clone)]
enum Op {
    Save {
        page: usize,
        blocks: Vec<Block>,
    },
    EditSubtree {
        page: usize,
        pick: usize,
        blocks: Vec<Block>,
    },
    Rename {
        from: usize,
        to: usize,
    },
    Open {
        page: usize,
    },
}

const NAMES: [&str; 6] = ["A", "B", "C", "D", "2026-01-01", "2026-01-02"];
const CONTENT: [&str; 12] = [
    "",
    "x",
    "y\nsecond line",
    "[[A]]",
    "see [[B]] and [[C]]",
    "`[[A]]` code",
    "[[2026-01-01]]",
    "[[A]] twice [[A]]",
    "[[D]]",
    "[[2026-01-02]] [[B]]",
    "#A, then #[[B]] and #2026-01-01",
    "#D",
];

fn blocks() -> impl Strategy<Value = Vec<Block>> {
    prop::collection::vec((0..3usize, 0..CONTENT.len()), 0..6).prop_map(|raw| {
        let mut out: Vec<Block> = Vec::new();
        for (depth, content) in raw {
            let depth = out.last().map_or(0, |p| depth.min(p.depth + 1));
            out.push(Block {
                depth,
                content: CONTENT[content].to_string(),
            });
        }
        out
    })
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        4 => (0..NAMES.len(), blocks()).prop_map(|(page, blocks)| Op::Save { page, blocks }),
        3 => (0..NAMES.len(), 0..8usize, blocks()).prop_map(|(page, pick, blocks)| Op::EditSubtree { page, pick, blocks }),
        2 => (0..4usize, 0..4usize).prop_map(|(from, to)| Op::Rename { from, to }),
        2 => (0..NAMES.len()).prop_map(|page| Op::Open { page }),
    ]
}

fn plain(blocks: &[StoredBlock]) -> Vec<Block> {
    blocks
        .iter()
        .map(|b| Block {
            depth: b.depth,
            content: b.content.clone(),
        })
        .collect()
}

/// What was saved is what is stored, unless the page was all-empty and got removed.
fn assert_stored(stored: &[StoredBlock], expected: &[Block]) -> Result<(), TestCaseError> {
    let removed_as_empty = stored.is_empty() && expected.iter().all(|b| b.content.is_empty());
    prop_assert!(
        plain(stored) == expected || removed_as_empty,
        "stored {stored:?}, expected {expected:?}"
    );
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    #[test]
    fn random_edits_never_break_the_data_rules(ops in prop::collection::vec(op(), 1..30)) {
        // One database for all cases; each case gets its own (isolated) graph.
        thread_local! { static DB: std::cell::RefCell<(TempDb, usize)> = std::cell::RefCell::new((TempDb::new(), 0)); }
        DB.with_borrow_mut(|(t, case)| {
            *case += 1;
            let g = t.db.create_graph(&format!("case {case}")).unwrap().id;
            let mut open = NAMES[0].to_string();

            for op in ops {
                match op {
                    Op::Save { page, blocks } => {
                        t.db.save_page(g, NAMES[page], &blocks, Some(&open)).unwrap();
                        assert_stored(&t.db.load_page(g, NAMES[page]).unwrap().blocks, &blocks)?;
                    }
                    Op::EditSubtree { page, pick, blocks } => {
                        let before = t.db.load_page(g, NAMES[page]).unwrap().blocks;
                        if before.is_empty() { continue; }
                        let start = pick % before.len();
                        let base = before[start].depth;
                        let end = before[start + 1..].iter().position(|b| b.depth <= base).map_or(before.len(), |n| start + 1 + n);
                        t.db.save_subtree(g, &[before[start].id], &blocks, Some(&open)).unwrap();

                        // Everything outside the subtree is untouched, ids included.
                        let mut expected = plain(&before[..start]);
                        expected.extend(blocks.iter().map(|b| Block { depth: base + b.depth, content: b.content.clone() }));
                        expected.extend(plain(&before[end..]));
                        let after = t.db.load_page(g, NAMES[page]).unwrap().blocks;
                        assert_stored(&after, &expected)?;
                        if !after.is_empty() {
                            let outside = |all: &[StoredBlock], range: std::ops::Range<usize>| all[range].iter().map(|b| b.id).collect::<Vec<_>>();
                            prop_assert_eq!(outside(&after, 0..start), outside(&before, 0..start));
                            let tail = before.len() - end;
                            prop_assert_eq!(outside(&after, after.len() - tail..after.len()), outside(&before, end..before.len()));
                        }
                    }
                    Op::Rename { from, to } => {
                        match t.db.rename_page(g, NAMES[from], NAMES[to], true, Some(&open)) {
                            Ok(_) => if open == NAMES[from] { open = NAMES[to].to_string(); },
                            Err(Error::NotFound | Error::InvalidName | Error::EmptyName) => {}
                            Err(other) => prop_assert!(false, "rename failed: {other}"),
                        }
                    }
                    Op::Open { page } => {
                        t.db.leave_page(g, &open).unwrap();
                        open = NAMES[page].to_string();
                    }
                }
                let checked = t.db.check_integrity(g, Some(&open));
                prop_assert!(checked.is_ok(), "{checked:?}");
            }
            Ok(())
        })?;
    }
}
