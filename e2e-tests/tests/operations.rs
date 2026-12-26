//! What happens to the data when the program is killed, loses its terminal,
//! is resized or gets a flood of text.

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use lv_e2e::{App, COLS, GRAPH, PASSWORD, ROWS, today};

const SAVED: &str = "- practice at dawn, breath even";

/// A database with one saved block on today's journal, the program still
/// running with the cursor at the end of that block.
fn with_a_saved_block(name: &str) -> App {
    let app = App::create(name);
    app.type_text(SAVED.trim_start_matches("- "));
    app.wait_stored(GRAPH, &today(), SAVED);
    app
}

/// What every abrupt end must leave: a database that opens, keeps every
/// rule, and still has what was saved before.
fn the_saved_block_is_safe(mut app: App) {
    // Before the database is opened again: that may tidy up what is left.
    app.nowhere_in_plain_text(SAVED.trim_start_matches("- "));
    app.nowhere_in_plain_text(PASSWORD);
    app.check_database();
    let stored = app.stored(GRAPH, &today());
    assert!(stored.starts_with(SAVED), "in the file: {stored:?}");
    app.start();
    app.unlock();
    app.see(SAVED.trim_start_matches("- "));
    app.quit();
}

#[test]
fn killed_while_typing() {
    let app = with_a_saved_block("killed_while_typing");
    app.type_text(" and then a thought that is not");
    app.signal("KILL");
    assert_eq!(app.wait_exit(), None);
    the_saved_block_is_safe(app);
}

#[test]
fn ended_with_term() {
    let app = with_a_saved_block("ended_with_term");
    app.type_text(" and one more word");
    app.signal("TERM");
    assert_eq!(app.wait_exit(), None);
    the_saved_block_is_safe(app);
}

#[test]
fn the_terminal_is_closed() {
    let app = with_a_saved_block("the_terminal_is_closed");
    app.type_text(" and one more word");
    app.close_terminal();
    the_saved_block_is_safe(app);
}

/// An export with `pages` pages of ten blocks each.
fn export(pages: usize) -> String {
    let mut edn = String::from("{:version 1,\n :blocks\n (");
    for page in 0..pages {
        write!(
            edn,
            "{{:block/id #uuid \"00000000-0000-4000-8000-{page:012x}\", \
             :block/page-name \"Class {page}\", :block/properties nil, \
             :block/format :markdown, :block/children ("
        )
        .unwrap();
        for block in 0..10 {
            let id = page * 10 + block;
            write!(
                edn,
                "{{:block/id #uuid \"00000000-0000-4000-9000-{id:012x}\", \
                 :block/properties nil, :block/format :markdown, :block/children [], \
                 :block/content \"class {page}, note {block}: calm and steady\"}}"
            )
            .unwrap();
        }
        edn.push_str(")}\n");
    }
    edn.push_str(")}\n");
    edn
}

const PAGES: usize = 4000;

/// Imports [`PAGES`] pages into a new graph, and comes back while they are
/// being written to the file.
fn in_the_middle_of_an_import(name: &str) -> App {
    let mut app = with_a_saved_block(name);
    app.quit();
    let file = app.dir().join("classes.edn");
    std::fs::write(&file, export(PAGES)).unwrap();
    let size = |app: &App| std::fs::metadata(app.database()).unwrap().len();
    let before = size(&app);

    app.start_import(&file);
    app.see("new graph \"classes\"");
    app.type_text(PASSWORD);
    app.key("Enter");
    app.see("Importing…");
    let start = Instant::now();
    while size(&app) == before {
        assert!(start.elapsed().as_secs() < 20, "nothing is written");
        std::thread::sleep(Duration::from_millis(5));
    }
    // The export is plain text, and not the program's.
    std::fs::remove_file(file).unwrap();
    app
}

/// The new graph has every page of the export or none of them.
#[test]
fn killed_during_a_large_import() {
    let app = in_the_middle_of_an_import("killed_during_a_large_import");
    app.signal("KILL");
    assert_eq!(app.wait_exit(), None);
    // What SQLite left behind to undo the half of it, encrypted too.
    assert!(app.dir().join("journal.db-journal").exists());
    app.nowhere_in_plain_text("calm and steady");
    let imported = app.stored_pages("classes").len();
    assert!(imported == 0 || imported == PAGES, "{imported} pages");
    the_saved_block_is_safe(app);
}

/// `Ctrl-Q` gives the terminal back at once. The program ends when the import
/// is done and the database is closed.
#[test]
fn quit_during_a_large_import() {
    let app = in_the_middle_of_an_import("quit_during_a_large_import");
    app.key("Ctrl+Q");
    app.gone("Importing…");
    assert!(app.is_running(), "the import was over already");
    app.terminal_is_given_back();
    assert_eq!(app.wait_exit(), Some(0));
    // The import was finished, not cut off.
    app.nowhere_in_plain_text("calm and steady");
    app.check_database();
    assert_eq!(app.stored_pages("classes").len(), PAGES);
    assert_eq!(app.stored(GRAPH, &today()), SAVED);
}

/// The terminal shrinks to almost nothing and grows back while a block is
/// being written.
#[test]
fn resized_while_writing() {
    let app = with_a_saved_block("resized_while_writing");
    let mut written = SAVED.to_string();
    for (cols, rows) in [(40, 10), (12, 4), (2, 1), (COLS, ROWS)] {
        app.resize(cols, rows);
        // Drawn at this size: the status bar ends with the graph's name, or
        // with the part of it that has room.
        let end = if cols < 5 { &GRAPH[..1] } else { GRAPH };
        app.wait_for(&format!("the size {cols} x {rows}"), |screen| {
            let last = screen.lines().last().unwrap_or_default();
            last.trim_end().ends_with(end)
        });
        app.type_text("!");
        written.push('!');
        app.wait_stored(GRAPH, &today(), &written);
    }
    app.see(written.trim_start_matches("- "));
    app.finish(GRAPH, &today(), &written, &["breath even!!!!"]);
}

/// Three hundred pasted blocks arrive whole, and are one undo step.
#[test]
fn a_large_paste() {
    const LINES: usize = 300;
    let app = with_a_saved_block("a_large_paste");
    app.key("Enter");
    let mut pasted = String::from("notes from the workshop");
    let mut stored = format!("{SAVED}\n- notes from the workshop");
    for line in 1..=LINES {
        write!(pasted, "\n- workshop note {line}").unwrap();
        write!(stored, "\n- workshop note {line}").unwrap();
    }
    app.paste(&pasted);
    app.see(&format!("workshop note {LINES}"));
    app.wait_stored(GRAPH, &today(), &stored);

    app.key("Ctrl+Z");
    app.gone("workshop note");
    app.wait_stored(GRAPH, &today(), SAVED);
    app.key("Ctrl+R");
    app.see(&format!("workshop note {LINES}"));

    app.finish(GRAPH, &today(), &stored, &["workshop note"]);
}
