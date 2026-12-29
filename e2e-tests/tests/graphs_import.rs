//! The manual's *Graphs list* and *Import from Logseq*.

use std::path::Path;

use lv_e2e::{App, GRAPH, PASSWORD, today};

/// *Graphs list*: a second graph for teaching, switching between the two,
/// and a new name for one.
#[test]
fn graphs_list() {
    let app = App::create("graphs_list");
    let page = today();
    app.type_text("morning practice, calm and slow");
    app.wait_stored(GRAPH, &page, "- morning practice, calm and slow");

    // g in NAV mode: the graphs list.
    app.key("Escape");
    app.see(" NAV ");
    app.key("g");
    app.see(&format!("▶ {GRAPH}"));
    // ↓ selects. Enter on + New graph: type a name, Esc cancels.
    app.key("Down");
    app.see("▶ + New graph");
    app.key("Enter");
    app.gone("+ New graph");
    app.type_text("Evenings");
    app.see("Evenings");
    app.key("Escape");
    app.see("▶ + New graph");
    app.gone("Evenings");
    // Again, and Enter creates it: it opens on today's journal.
    app.key("Enter");
    app.gone("+ New graph");
    app.type_text("Teaching notes");
    app.see("Teaching notes");
    app.key("Enter");
    app.see(" EDIT ");
    app.gone("morning practice");
    app.see("Teaching notes");
    app.type_text("class plan: begin with quiet breath");
    app.wait_stored(
        "Teaching notes",
        &page,
        "- class plan: begin with quiet breath",
    );

    // The list is A→Z. ↓ and Enter open the first graph again, on today's
    // journal.
    app.key("Escape");
    app.see(" NAV ");
    app.key("g");
    app.see("▶ Teaching notes");
    app.key("Down");
    app.see(&format!("▶ {GRAPH}"));
    app.key("Enter");
    app.see("morning practice, calm and slow");
    app.gone("class plan");

    // r renames the selected graph: Esc cancels, Enter keeps the new name.
    app.key("Escape");
    app.see(" NAV ");
    app.key("g");
    app.see(&format!("▶ {GRAPH}"));
    app.key("Up");
    app.see("▶ Teaching notes");
    app.key("r");
    app.gone("▶ Teaching notes");
    app.type_text(" draft");
    app.see("Teaching notes draft");
    app.key("Escape");
    app.see("▶ Teaching notes");
    app.gone("draft");
    app.key("r");
    app.gone("▶ Teaching notes");
    app.keys("Backspace", "Teaching notes".len());
    app.type_text("Class notes");
    app.see("Class notes");
    app.key("Enter");
    app.see("▶ Class notes");
    app.gone("Teaching notes");

    // Esc: back to the journals.
    app.key("Escape");
    app.gone("+ New graph");
    app.see(" NAV ");

    // The renamed graph opens with what was written in it.
    app.key("g");
    app.see(&format!("▶ {GRAPH}"));
    app.key("Up");
    app.see("▶ Class notes");
    app.key("Enter");
    app.see("class plan: begin with quiet breath");

    assert_eq!(app.stored_graphs(), ["Class notes", GRAPH]);
    assert_eq!(
        app.stored(GRAPH, &page),
        "- morning practice, calm and slow"
    );
    app.finish(
        "Class notes",
        &page,
        "- class plan: begin with quiet breath",
        &["class plan: begin with quiet breath", "Class notes"],
    );
}

/// A small made-up Logseq EDN export: two journals, two years apart, and a
/// page.
const EXPORT: &str = r#"{:version 1,
 :blocks
 ({:block/page-name "Jan 5th, 2025",
   :block/children
   ({:block/content "[[Tree pose]] was shaky, then steady"})}
  {:block/page-name "Dec 6th, 2026",
   :block/children
   ({:block/content "calmer than on [[Jan 5th, 2025]]"}
    {:block/content "NOW practice Mountain pose daily"}
    {:block/content "TODO rest on Sunday"})}
  {:block/page-name "Tree pose",
   :block/children
   ({:block/content "slow breath, quiet balance"})})}
"#;

/// The journal of Dec 6th, 2026 as log-vault stores it.
const JOURNAL: &str = "- calmer than on [[2025-01-05]]\n\
                       - DOING practice Mountain pose daily\n\
                       - TODO rest on Sunday";

/// *Import from Logseq*: into a new database, into an existing one, and
/// files that can't be imported.
#[test]
fn import_from_logseq() {
    let mut app = App::new("import_from_logseq");
    let export = app.dir().join("practice.edn");
    std::fs::write(&export, EXPORT).unwrap();

    // No database yet: the usual create form, and a Graph field holding the
    // file's name. The line below says what will happen.
    app.start_import(Path::new("practice.edn"));
    app.see("Create database");
    app.see("[ practice ");
    app.see("practice.edn → new graph \"practice\"");
    // Change the Graph field to name the graph.
    app.keys("Tab", 2);
    app.keys("Backspace", "practice".len());
    app.type_text("Old practice");
    app.see("practice.edn → new graph \"Old practice\"");
    // Password, the same again, Enter.
    app.key("Tab");
    app.type_text(PASSWORD);
    app.key("Enter");
    app.type_text(PASSWORD);
    app.key("Enter");
    // The new graph opens and the status bar says what came in. The count
    // has the pages of the task states, TODO and DOING, too.
    app.see("Imported 5 pages, 5 blocks into \"Old practice\"");
    app.see("# Tree pose");
    assert_eq!(app.stored_graphs(), ["Old practice"]);
    // Journals become dates and references follow; NOW becomes DOING.
    assert_eq!(app.stored("Old practice", "2026-12-06"), JOURNAL);
    assert_eq!(
        app.stored("Old practice", "2025-01-05"),
        "- [[Tree pose]] was shaky, then steady"
    );
    assert_eq!(
        app.stored("Old practice", "Tree pose"),
        "- slow breath, quiet balance"
    );
    app.click("# Tree pose");
    app.see("slow breath, quiet balance");
    app.see("2025-01-05");
    app.see("was shaky, then steady");
    app.quit();

    // A database exists: the form asks for the password and the graph name.
    app.start_import(Path::new("practice.edn"));
    app.see("Open database");
    app.see("[ practice ");
    // A name another graph has is refused.
    app.key("Tab");
    app.keys("Backspace", "practice".len());
    app.type_text("Old practice");
    app.see("new graph \"Old practice\"");
    app.key("Up");
    app.type_text(PASSWORD);
    app.key("Enter");
    app.see("That name is already used");
    // Type another one and the password again.
    app.key("Tab");
    app.keys("Backspace", "Old practice".len());
    app.type_text("Second copy");
    app.see("new graph \"Second copy\"");
    app.key("Up");
    app.type_text(PASSWORD);
    app.key("Enter");
    app.see("Imported 5 pages, 5 blocks into \"Second copy\"");
    // It is a new graph; the other one is not touched.
    assert_eq!(app.stored_graphs(), ["Old practice", "Second copy"]);
    assert_eq!(app.stored("Old practice", "2026-12-06"), JOURNAL);
    assert_eq!(app.stored("Second copy", "2026-12-06"), JOURNAL);
    app.quit();
    // The .edn file is not encrypted: delete it when you are done.
    std::fs::remove_file(&export).unwrap();

    // A file that can't be read: the program says why and ends, before it
    // asks for the password.
    app.start_import(Path::new("missing.edn"));
    app.see("Can't read missing.edn: no such file");
    assert_eq!(app.wait_exit(), Some(1));

    // A file that can't be converted: nothing is written, the message says
    // why, and the existing database opens as it was.
    std::fs::write(app.dir().join("broken.edn"), "{:version 1\n :blocks (").unwrap();
    app.start_import(Path::new("broken.edn"));
    app.see("Open database");
    app.type_text(PASSWORD);
    app.key("Enter");
    app.see("Not EDN: line 2, column 11");
    app.see(" EDIT ");
    // The graph used last is open, and there is no new one.
    app.key("Escape");
    app.see(" NAV ");
    app.key("g");
    app.see("▶ Second copy");
    assert_eq!(app.stored_graphs(), ["Old practice", "Second copy"]);

    // With no database yet, none is created.
    let mut fresh = App::new("import_from_logseq");
    std::fs::write(fresh.dir().join("broken.edn"), "{:version 1\n :blocks (").unwrap();
    fresh.start_import(Path::new("broken.edn"));
    fresh.see("Create database");
    fresh.type_text(PASSWORD);
    fresh.key("Enter");
    fresh.type_text(PASSWORD);
    fresh.key("Enter");
    fresh.see("Not EDN: line 2, column 11");
    assert!(!fresh.database().exists(), "a database was created");

    app.finish(
        "Second copy",
        "2026-12-06",
        JOURNAL,
        &["Second copy", "# Tree pose"],
    );
}

/// The files of the small Logseq graph used below.
const FILES: [&str; 3] = [
    "assets/tree-pose_1796515200000_0.png",
    "assets/week_plan_1796515200001_0.pdf",
    "assets/breath_1796515200002_0.csv",
];

/// The program with the small Logseq graph just imported. Its folder is
/// deleted again.
#[track_caller]
fn with_files(name: &str) -> App {
    let mut app = App::new(name);
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../crates/lv-import/tests/graph");
    let graph = app.dir().join("logseq");
    std::fs::create_dir_all(graph.join("assets")).unwrap();
    for file in ["practice.edn"].iter().chain(&FILES) {
        std::fs::copy(from.join(file), graph.join(file)).unwrap();
    }
    app.start_import(Path::new("logseq/practice.edn"));
    app.see("[ practice ");
    for _ in 0..2 {
        app.type_text(PASSWORD);
        app.key("Enter");
    }
    app.key("Enter");
    // One file that the export links to is not in the folder.
    app.see("Imported 2 pages, 5 blocks, 3 files into \"practice\", 1 file not found");
    // The folder is not encrypted: delete it when you are done.
    std::fs::remove_dir_all(&graph).unwrap();
    app
}

/// *Import from Logseq*: the files in `assets` beside the export come in too,
/// and can be linked to.
#[test]
fn an_import_brings_files() {
    let app = with_files("an_import_brings_files");
    // Search finds a block by the name of its file. The text of a link is
    // shown, or the name of the file, underlined.
    app.key("Escape");
    app.see(" NAV ");
    app.key("f");
    app.type_text("week_plan");
    app.see("the plan: week plan and breath.csv");
    app.key("Enter");
    app.see("┌ 2026-12-06");
    app.key("Escape");
    app.see(" NAV ");
    app.see("Tree pose today tree-pose.png calm");
    assert!(app.cell_of("tree-pose.png").underline);
    assert!(app.cell_of("breath.csv").underline);
    // One that is not there stays as Logseq wrote it.
    app.see("lost ![old.jpg](../assets/old");

    // Link to a file again, with your own words.
    app.click("# Tree pose");
    app.see("same picture again slow breath");
    app.click("slow breath");
    app.see(" EDIT ");
    app.key("End");
    app.key("Enter");
    app.type_text("for Monday: [my plan]((file:pla");
    app.see("▶ week_plan.pdf");
    app.key("Enter");
    app.key("Escape");
    app.see("for Monday: my plan");
    assert!(app.cell_of("my plan").underline);

    // The ids were made by the program: take them from the file.
    let journal = app.stored("practice", "2026-12-06");
    let id = |text: &str| {
        let start = journal.find(&format!("[{text}](")).unwrap() + text.len() + 2;
        journal[start..]
            .split_inclusive("))")
            .next()
            .unwrap()
            .to_string()
    };
    let page = format!(
        "- same picture again [slow breath]{}\n- for Monday: [my plan]{}",
        id("tree-pose.png"),
        id("week plan"),
    );
    app.wait_stored("practice", "Tree pose", &page);
    // Nothing of a file is readable outside the database.
    for text in ["day,minutes", "Week plan: Mountain pose"] {
        app.nowhere_in_plain_text(text);
    }
    app.finish("practice", "Tree pose", &page, &["# Tree pose"]);
}

/// *Files list*: every file with its size, day and blocks; the way to its
/// blocks; and deleting one.
#[test]
fn files_list() {
    let app = with_files("files_list");
    let journal = app.stored("practice", "2026-12-06");
    app.key("Escape");
    app.see(" NAV ");
    app.key("l");
    app.see(" Files ");
    for text in ["tree-pose.png", "130 bytes", "in 2 blocks"] {
        app.see(text);
    }
    app.see("week_plan.pdf");
    app.see("breath.csv");
    // The files are stored in the order the blocks name them: the last first.
    app.key("PageDown");
    app.see("▶ tree-pose.png");
    app.key("PageUp");
    app.gone("▶ tree-pose.png");

    // Enter: the blocks that hold the chosen file.
    app.key("PageDown");
    app.key("Enter");
    app.see(" Search ");
    app.see("Tree pose today tree-pose.png calm");
    app.see("same picture again slow breath");
    app.key("Escape");
    app.gone(" Search ");

    // d asks before it deletes: n keeps the file, y deletes it.
    app.key("l");
    app.see(" Files ");
    app.key("PageDown");
    app.key("d");
    app.see("Delete \"tree-pose.png\"?");
    app.see("2 blocks point at it. This can't be undone.");
    app.key("n");
    app.gone("Delete \"tree-pose.png\"?");
    app.see("▶ tree-pose.png");
    app.key("d");
    app.see("Delete \"tree-pose.png\"?");
    app.key("y");
    app.see("Deleted \"tree-pose.png\"");
    app.gone("130 bytes");
    app.see("week_plan.pdf");
    app.key("Escape");
    app.gone(" Files ");

    // The text of the blocks stays, with a link that is dim now.
    app.click("# Tree pose");
    app.see("same picture again slow breath");
    app.see(" NAV ");
    assert!(!app.cell_of("slow breath").underline);
    app.key("l");
    app.see("week_plan.pdf");
    app.gone("130 bytes");
    app.key("Escape");
    app.gone(" Files ");
    app.finish("practice", "2026-12-06", &journal, &["# Tree pose"]);
}

/// *Import from Logseq*: what you are told when the pages can't be stored,
/// and when the config file has a mistake too.
#[test]
fn an_import_says_what_happened() {
    let mut app = App::create("an_import_says_what_happened");
    app.type_text("steady in Tree pose today");
    app.see("steady in Tree pose today");
    app.quit();
    std::fs::write(app.dir().join("practice.edn"), EXPORT).unwrap();
    let read_only = |app: &App, on: bool| {
        let file = app.database();
        let mut permissions = std::fs::metadata(&file).unwrap().permissions();
        permissions.set_readonly(on);
        std::fs::set_permissions(&file, permissions).unwrap();
    };

    // The database file can't be written to: none of the pages are kept,
    // the database opens as it was, and the message says why.
    read_only(&app, true);
    app.start_import(Path::new("practice.edn"));
    app.see("Open database");
    app.type_text(PASSWORD);
    app.key("Enter");
    app.see("Import failed: ");
    app.see("steady in Tree pose today");
    app.pause(1500);
    app.quit();
    read_only(&app, false);
    assert_eq!(app.stored_graphs(), [GRAPH]);

    // A mistake in the config file: the import's message and the warning
    // are both shown.
    let broken = "[layout]\neditor_width_percent = 5\n";
    std::fs::create_dir_all(app.config_file().parent().unwrap()).unwrap();
    std::fs::write(app.config_file(), broken).unwrap();
    app.start_import(Path::new("practice.edn"));
    app.see("config.toml ignored");
    app.type_text(PASSWORD);
    app.key("Enter");
    app.see("Imported 5 pages, 5 blocks into \"practice\"");
    app.see("config.toml ignored");
    app.pause(1500);
    assert_eq!(app.stored_graphs(), [GRAPH, "practice"]);
    // The export is not encrypted: delete it when you are done.
    std::fs::remove_file(app.dir().join("practice.edn")).unwrap();

    app.finish(
        "practice",
        "Tree pose",
        "- slow breath, quiet balance",
        &["# Tree pose", "config.toml ignored"],
    );
}
