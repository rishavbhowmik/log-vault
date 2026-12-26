//! The four scenes of the README. Each is a test of what the README says,
//! and, run with `LV_RECORD=1`, the GIF beside it: `docs/demo/<name>.gif`.

use lv_e2e::{App, GRAPH, day, today};

/// What a class left behind, for the days before today.
const NOTES: [&str; 8] = [
    "- 30 min evening practice\n  - arrived restless, left calm\n  - breath was short in [[Tree pose]] #breath",
    "- rest day\n  - a slow walk and early sleep",
    "- 45 min morning practice\n  - found my balance on the second try #balance\n  - [[Mountain pose]] feels like home",
    "- 20 min before work\n  - counted ten slow breaths #breath\n  - teacher said: slow is steady",
    "- 60 min weekend class\n  - a wobble in [[Tree pose]], then stillness\n  - energy up for the whole day",
    "- 30 min at home\n  - intention: patience\n  - remembered it only at the end",
    "- 45 min morning practice\n  - steady balance today #balance\n  - one thing learned: soft eyes help",
    "- 15 min before bed\n  - even breath, quiet mind #breath",
];

/// A journal with an entry on each of the `days` days before today.
fn journal(name: &str, days: i64) -> App {
    let pages: Vec<(String, String)> = (1..=days)
        .map(|ago| {
            let note = NOTES[usize::try_from(ago - 1).unwrap() % NOTES.len()];
            (day(ago), note.to_string())
        })
        .collect();
    let mut app = App::with_pages(name, &pages);
    app.start();
    app.unlock();
    app
}

/// *A page for every day*: today's page is there, an entry is a few nested
/// blocks, a task is one word.
#[test]
fn journal_scene() {
    let mut app = journal("journal_scene", 30);
    app.see(&format!("▶ {}", today()));
    app.record("journal");
    app.pause(800);
    app.type_text("45 min morning practice");
    app.key("Enter");
    app.key("Tab");
    app.type_text("arrived tired, left calm");
    app.key("Enter");
    app.type_text("breath got short in [[Tree pose]]");
    app.key("Enter");
    app.key("Shift+Tab");
    app.type_text("TODO hold the balance ten breaths longer");
    // The Tasks box counts it.
    app.see("TODO                   1");
    app.pause(1500);
    // Yesterday is one row down in the journals.
    app.key("Escape");
    app.key("Left");
    app.key("Down");
    app.see("- 30 min evening practice");
    app.pause(1500);
    app.key("Down");
    app.see("- rest day");
    app.pause(1500);
    app.key("Up");
    app.see("- 30 min evening practice");
    app.key("Up");
    app.see("TODO hold the balance ten breaths longer");
    app.pause(1500);
    app.stop_recording();

    app.finish(
        GRAPH,
        &today(),
        "- 45 min morning practice\n  \
         - arrived tired, left calm\n  \
         - breath got short in [[Tree pose]]\n\
         - TODO hold the balance ten breaths longer",
        &["TODO hold the balance ten breaths longer"],
    );
}

/// *Links*: a page collects every day that named it, and `((` points at one
/// block of another day.
#[test]
fn links_scene() {
    let mut app = journal("links_scene", 30);
    app.record("links");
    app.pause(800);
    // The name is offered while it is typed.
    app.type_text("steadier today in [[Tr");
    app.see_times("Tree pose", 2);
    app.pause(900);
    app.key("Enter");
    app.see("steadier today in [[Tree pose]]");
    app.pause(600);
    // Its page holds every day that named it.
    app.key("Ctrl+]");
    app.see("Open link");
    app.pause(900);
    app.key("Enter");
    app.see("┌ Tree pose");
    app.see("a wobble in [[Tree pose]], then stillness");
    app.see("steadier today in [[Tree pose]]");
    app.pause(2500);
    app.key("Ctrl+O");
    app.see(&format!("┌ {}", today()));
    app.see("(none)");
    // One block of another day, found by a word of it.
    app.key("Enter");
    app.type_text("as the teacher said: ((");
    app.see("search all blocks");
    app.pause(900);
    app.type_text("slow is");
    app.see("teacher said: slow is steady");
    app.gone("a slow walk");
    app.pause(1200);
    app.key("Enter");
    app.key("Escape");
    // Out of the block, the reference reads as the text it points at.
    app.gone("((");
    app.see("teacher said: slow is steady");
    app.pause(2500);
    app.stop_recording();

    let stored = app.stored(GRAPH, &today());
    assert!(stored.contains("- as the teacher said: (("), "{stored}");
    app.finish(
        GRAPH,
        &today(),
        &stored,
        &["steadier today in [[Tree pose]]"],
    );
}

/// *Search*: a year of entries, found while the word is typed.
#[test]
fn search_scene() {
    let mut app = journal("search_scene", 365);
    app.type_text("looking back over the year");
    app.record("search");
    app.pause(800);
    app.key("Escape");
    app.key("f");
    app.type_text("balance");
    app.see("steady balance today");
    app.pause(1800);
    app.type_text(" second");
    app.see("found my balance on the second try");
    app.pause(1500);
    app.key("Down");
    app.pause(600);
    // Enter opens the day, with the cursor at the match.
    app.key("Enter");
    app.see(" EDIT ");
    app.see("- 45 min morning practice");
    app.pause(2000);
    app.stop_recording();

    app.finish(
        GRAPH,
        &today(),
        "- looking back over the year",
        &["looking back over the year"],
    );
}

/// *Private*: the file holds nothing one can read.
#[test]
fn private_scene() {
    let mut app = App::new("private_scene");
    app.start_shell();
    app.record("private");
    app.pause(600);
    app.type_text("log-vault journal.db");
    app.key("Enter");
    app.see("Create database");
    app.pause(900);
    for field in [lv_e2e::PASSWORD, lv_e2e::PASSWORD, GRAPH] {
        app.type_text(field);
        app.key("Enter");
    }
    app.see(" EDIT ");
    app.type_text("a quiet thought, only for me");
    app.pause(1200);
    app.key("Ctrl+Q");
    app.see("$ ");
    // Nothing of it can be found in the file.
    app.type_text("grep -c 'only for me' journal.db");
    app.key("Enter");
    app.see_row("0");
    app.pause(2500);
    app.stop_recording();
    app.check_database();
    let stored = app.stored(GRAPH, &today());
    assert_eq!(stored, "- a quiet thought, only for me");
    app.nowhere_in_plain_text("only for me");
    app.nowhere_in_plain_text(lv_e2e::PASSWORD);
}
