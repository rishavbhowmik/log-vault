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
