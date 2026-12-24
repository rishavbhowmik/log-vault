//! Storage behaviour: the integrity rules (docs/concepts.md, "Integrity: the
//! rules that must always hold") and regression scenarios.
//! `Db` re-checks integrity after every write in debug builds, so every test
//! here also proves the rules held at each step.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use lv_core::{Block, parse};
use lv_store::{Db, Error, Id, Outcome, Start, StoredBlock};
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
fn each_linked_block_has_its_own_blocks_above() {
    let mut t = TempDb::new();
    let g = t.graph;
    t.save(
        "Tree",
        "- a\n  - b\n    - [[Oak]] 1\n      - under\n    - [[Oak]] 2\n  - [[Oak]] 3\n- [[Oak]] 4\n- c\n  - [[Oak]] 5",
    );
    let oaks = t.db.load_page(g, "Oak").unwrap().linked.remove(0).refs;
    let paths: Vec<String> = oaks
        .iter()
        .map(|oak| {
            let above: Vec<&str> = oak.above.iter().map(|(_, text)| &**text).collect();
            format!("{} > {}", above.join(" "), oak.blocks[0].content)
        })
        .collect();
    assert_eq!(
        paths,
        [
            "a b > [[Oak]] 1",
            "a b > [[Oak]] 2",
            "a > [[Oak]] 3",
            " > [[Oak]] 4",
            "c > [[Oak]] 5"
        ]
    );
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
    // It comes with the blocks above it. A top-level block has none.
    let morning = t.blocks("2026-12-06")[0].id;
    assert_eq!(coffee[0].above, [(morning, "Morning".to_string())]);
    assert_eq!(view.linked[1].refs[0].above, []);

    // A block alone is shown the same way, wherever the count starts.
    let alone = t.db.load_block(g, Start::Page("2026-12-06"), 1).unwrap();
    assert_eq!(
        (alone.source.name.as_str(), &alone.refs),
        ("2026-12-06", coffee)
    );
    let place = t.db.load_block(g, Start::Block(coffee[0].root), 1).unwrap();
    let above: Vec<&str> = place.refs[0]
        .above
        .iter()
        .map(|(_, text)| &**text)
        .collect();
    assert_eq!(above, ["Morning", "coffee with [[Alice]]"]);
    assert_eq!(
        lv_core::render(&place.refs[0].blocks),
        "- at [[Alice]]'s place"
    );
    for (start, skip) in [
        (Start::Page("2026-12-06"), 4),
        (Start::Page("Nobody"), 0),
        (Start::Block(0), 0),
    ] {
        assert!(matches!(
            t.db.load_block(g, start, skip),
            Err(Error::NotFound)
        ));
    }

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
        "- [[Alice]] and [[alice]] and [[Bob]]\n- no reference here",
    );
    t.save(
        "2026-12-06",
        "- `[[Alice]]` in code\n- real [[ALICE]] #Alice",
    );
    t.save("Alice", "- own line");

    // Only blocks in the index for Alice are written. Every link to the
    // page is rewritten, whatever its case. Code untouched.
    let out = t.db.rename_page(g, "Alice", "Alicia", false, None).unwrap();
    assert_eq!((out.updated, out.renamed), (2, 1));
    assert_eq!(
        t.text("2026-12-01"),
        "- [[Alicia]] and [[Alicia]] and [[Bob]]\n- no reference here"
    );
    assert_eq!(
        t.text("2026-12-06"),
        "- `[[Alice]]` in code\n- real [[Alicia]] #Alicia"
    );
    assert_eq!(t.text("Alicia"), "- own line");
    assert_eq!(
        t.page_names(),
        ["2026-12-01", "2026-12-06", "Alicia", "Bob"]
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
    // A taken name is taken in any case, and the error names the page as stored.
    let taken = t.db.rename_page(g, "Alicia", "BOB", false, None);
    assert_eq!(taken.unwrap_err().to_string(), "\"Bob\" already exists");

    // Merge: blocks keep their ids, move after the target's blocks; the old
    // page is gone, and the target keeps its name.
    t.save("Bob", "- bob's own");
    let moved = t.ids("Alicia");
    t.db.rename_page(g, "Alicia", "BOB", true, None).unwrap();
    assert_eq!(t.text("Bob"), "- bob's own\n- own line");
    assert_eq!(t.ids("Bob")[1..], moved);
    assert_eq!(
        t.text("2026-12-01"),
        "- [[BOB]] and [[BOB]] and [[Bob]]\n- no reference here"
    );
    assert_eq!(t.page_names(), ["2026-12-01", "2026-12-06", "Bob"]);
}

#[test]
fn names_ignore_case() {
    let mut t = TempDb::new();
    let g = t.graph;
    // The first spelling written is the page's name. One page, one index row.
    let out = t.save(
        "2026-12-06",
        "- [[Rust]] and [[rust]] and #RUST\n- [[Ωmega]] [[ωMEGA]]",
    );
    assert_eq!(out.created, ["Rust", "Ωmega"]);
    assert_eq!(t.page_names(), ["2026-12-06", "Rust", "Ωmega"]);
    let view = t.db.load_page(g, "rUSt").unwrap();
    assert_eq!((view.name.as_str(), view.linked.len()), ("Rust", 1));
    // Saving under another case writes the same page, and keeps its name.
    t.save("RUST", "- a language");
    assert_eq!(t.text("rust"), "- a language");
    assert_eq!(t.page_names(), ["2026-12-06", "Rust", "Ωmega"]);

    // The list is A→Z whatever the case, and so is a position in it.
    t.save("apple", "- x");
    t.save("Banana", "- x");
    t.save("cherry", "- x");
    assert_eq!(
        t.db.page_names(g, 0, 9).unwrap(),
        ["apple", "Banana", "cherry", "Rust", "Ωmega"]
    );
    assert_eq!(t.db.pages_before(g, Some("CHERRY")).unwrap(), 2);
    assert_eq!(t.db.find_pages(g, "ΩM", 9).unwrap(), ["Ωmega"]);

    // A rename that only changes the case is not a merge. Links follow.
    let out = t.db.rename_page(g, "Rust", "rust", false, None).unwrap();
    assert_eq!((out.updated, out.renamed), (1, 1));
    assert_eq!(
        t.text("2026-12-06"),
        "- [[rust]] and [[rust]] and #rust\n- [[Ωmega]] [[ωMEGA]]"
    );
    assert_eq!(t.db.load_page(g, "RUST").unwrap().name, "rust");
    assert!(matches!(
        t.db.rename_page(g, "rust", "rust", false, None),
        Err(Error::InvalidName)
    ));
}

#[test]
fn task_states_are_pages() {
    let mut t = TempDb::new();
    let g = t.graph;
    let counts = |t: &TempDb| lv_core::STATES.map(|state| t.db.count_refs(g, state).unwrap());
    assert_eq!(counts(&t), [0; 4]);
    // Written any way, a state is a link to its page. One block counts once.
    t.save(
        "2026-12-06",
        "- TODO plain #todo\n- a #TODO\n  - b #[[Todo]]\n- c [[todo]]\n- no TODO\n- DONE",
    );
    t.save("Trip", "- LATER pack\n- DOING book");
    assert_eq!(counts(&t), [1, 4, 1, 1]);
    assert_eq!(t.db.load_page(g, "TODO").unwrap().linked.len(), 1);

    // Another page may be renamed; its tasks stay tasks.
    t.db.rename_page(g, "Trip", "Holiday", false, None).unwrap();
    assert_eq!(counts(&t), [1, 4, 1, 1]);
    t.save("Holiday", "- pack");
    assert_eq!(counts(&t), [0, 4, 0, 1]);

    // A state's page keeps its name.
    for (old, new) in [("TODO", "Someday"), ("todo", "ToDo")] {
        let refused = t.db.rename_page(g, old, new, true, None).unwrap_err();
        assert_eq!(refused.to_string(), "A task state can't be renamed");
    }
    // Merging into one makes its links tasks. The plain word stays plain.
    t.save("Trip", "- see [[Holiday]]");
    t.db.rename_page(g, "Holiday", "TODO", true, None).unwrap();
    assert_eq!(t.text("Trip"), "- see [[TODO]]");
    assert_eq!(counts(&t), [0, 5, 0, 1]);
}

#[test]
fn a_hierarchy_is_read_from_the_names() {
    let mut t = TempDb::new();
    let g = t.graph;
    for name in ["a/b", "A/b/c", "ab", "a b/c", "a/ x", "a0", "b/a/c"] {
        t.save(name, "- x");
    }
    t.save("2026-12-06", "- [[a]] [[A/B]] [[a/b/c]] #a/d [[ab]]");
    let children = |t: &TempDb, name: &str| t.db.load_page(g, name).unwrap().children;
    // Under `a`, at any depth, whatever the case. Not `ab`, `a b/c` or `a/ x`.
    assert_eq!(children(&t, "a"), ["a/b", "A/b/c", "a/d"]);
    assert_eq!(children(&t, "A/B"), ["A/b/c"]);
    assert_eq!(children(&t, "ab"), [] as [&str; 0]);
    // A parent needs no page of its own.
    assert_eq!(children(&t, "b"), ["b/a/c"]);

    // A rename takes the pages under it along, with every link to them.
    let out = t.db.rename_page(g, "a", "z", false, Some("a/b")).unwrap();
    assert_eq!(out.renamed, 4);
    assert_eq!(
        t.text("2026-12-06"),
        "- [[z]] [[z/B]] [[z/b/c]] #z/d [[ab]]"
    );
    assert_eq!(children(&t, "z"), ["z/b", "z/b/c", "z/d"]);
    assert_eq!(children(&t, "a"), [] as [&str; 0]);
    assert_eq!(t.text("z/b/c"), "- x");
    assert_eq!(
        t.page_names(),
        [
            "2026-12-06",
            "a b/c",
            "a/ x",
            "a0",
            "ab",
            "b/a/c",
            "z",
            "z/b",
            "z/b/c",
            "z/d"
        ]
    );

    // A name the pages under it can't sit under is refused, and nothing moves.
    assert!(matches!(
        t.db.rename_page(g, "z", "x/", false, None),
        Err(Error::ChildNames)
    ));
    assert_eq!(children(&t, "z").len(), 3);

    // Deeper under itself: each page makes room for the one above it.
    t.db.rename_page(g, "z", "z/b", false, None).unwrap();
    assert_eq!(children(&t, "z"), ["z/b", "z/b/b", "z/b/b/c", "z/b/d"]);
    assert_eq!(
        t.text("2026-12-06"),
        "- [[z/b]] [[z/b/B]] [[z/b/b/c]] #z/b/d [[ab]]"
    );

    // And back up again.
    t.db.rename_page(g, "z/b", "z", false, None).unwrap();
    assert_eq!(children(&t, "z"), ["z/b", "z/b/c", "z/d"]);
    t.db.rename_page(g, "z", "z/b", false, None).unwrap();

    // Taken names: asked once for all of them; with merge, each pair is merged.
    t.save("q/b", "- q's b");
    t.save("q/b/b", "- q's bb");
    let taken = t.db.rename_page(g, "z", "q", false, None).unwrap_err();
    assert_eq!(taken.to_string(), "\"q/b\" and 1 more already exist");
    assert_eq!(children(&t, "z").len(), 4);
    t.db.rename_page(g, "z", "q", true, None).unwrap();
    assert_eq!(children(&t, "q"), ["q/b", "q/b/b", "q/b/b/c", "q/b/d"]);
    assert_eq!(t.text("q/b/b"), "- q's bb\n- x");
    assert_eq!(children(&t, "z"), [] as [&str; 0]);

    // A parent without a page of its own can be renamed: its pages move.
    t.db.rename_page(g, "b", "c", false, None).unwrap();
    assert_eq!(children(&t, "c"), ["c/a/c"]);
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

/// Pages first, then journals. `A` and `a` are one page; `A/b` is under it.
const NAMES: [&str; 9] = [
    "todo",
    "A",
    "B",
    "a",
    "A/b",
    "B/c/d",
    "C",
    "2026-01-01",
    "2026-01-02",
];
const PAGES: usize = 7;
const CONTENT: [&str; 17] = [
    "TODO x",
    "DONE",
    "LATER #a [[todo]]",
    "[[a]] and [[a/B]]",
    "#B/c/d [[b/C]]",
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
        2 => (0..PAGES, 0..PAGES).prop_map(|(from, to)| Op::Rename { from, to }),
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
                        // The block alone: itself with what is under it, and its parents, outermost first.
                        let alone = t.db.load_block(g, Start::Page(NAMES[page]), start).unwrap().refs.remove(0);
                        let under: Vec<Block> = plain(&before[start..end]).into_iter().map(|b| Block { depth: b.depth - base, ..b }).collect();
                        let mut parents = Vec::new();
                        let mut next = before[start].parent;
                        while let Some(block) = next.and_then(|id| before.iter().find(|b| b.id == id)) {
                            parents.insert(0, (block.id, block.content.clone()));
                            next = block.parent;
                        }
                        prop_assert_eq!((alone.root, &alone.blocks, &alone.above), (before[start].id, &under, &parents));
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
                            Ok(_) => if let Some(to) = lv_core::moved(&open, NAMES[from], NAMES[to]) { open = to; },
                            Err(Error::NotFound | Error::InvalidName | Error::EmptyName | Error::StateRename) => {}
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
