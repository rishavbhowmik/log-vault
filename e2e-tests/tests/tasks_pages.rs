//! The manual's *Tasks*, *Hierarchy*, *Rename and merge* and *When pages
//! disappear*.

use lv_e2e::{App, COLS, GRAPH, ROWS, day, today};

/// *Tasks*: a block gets a state with Ctrl-T or by its words, the Tasks box
/// counts them, and a state can be opened and its blocks changed there.
#[test]
fn tasks() {
    let app = App::create("tasks");
    let page = today();
    app.type_text("45 min morning practice");
    app.key("Enter");
    app.type_text("Next time: hold the balance longer");
    // Ctrl-T: nothing -> TODO -> DOING -> DONE -> nothing.
    app.key("Ctrl+T");
    app.see("- TODO Next time");
    app.key("Ctrl+T");
    app.see("- DOING Next time");
    app.key("Ctrl+T");
    app.see("- DONE Next time");
    app.key("Ctrl+T");
    app.see("- Next time");
    app.key("Ctrl+T");
    app.see("- TODO Next time");
    // LATER is typed by hand. From there the key goes to DOING.
    app.key("Enter");
    app.type_text("LATER sit quietly before practice");
    app.see("LATER sit quietly");
    app.key("Ctrl+T");
    app.see("- DOING sit quietly");
    // A link to a state counts anywhere, in any case. The plain word counts
    // only first and in capitals.
    app.key("Enter");
    app.type_text("rest on Sunday #todo and breathe");
    app.key("Enter");
    app.type_text("a calm evening, [[DONE]] early");
    app.key("Enter");
    app.type_text("todo is not a TODO here");
    // The Tasks box counts the blocks in each state.
    app.see("TODO                   2");
    app.see("DOING                  1");
    app.see("DONE                   1");
    app.see("LATER                  0");

    // A DONE block is dim, except while you write in it.
    app.key("Up");
    app.key("End");
    app.type_text(" to bed");
    app.see("[[DONE]] early to bed");
    let plain = app.cell_of("Next time").fg;
    assert_eq!(app.cell_of("a calm evening").fg, plain);
    app.key("Escape");
    app.see(" NAV ");
    assert_ne!(app.cell_of("a calm evening").fg, plain);
    assert_eq!(app.cell_of("Next time").fg, plain);

    // Open a state: every block of it, each in its own box.
    app.click("TODO   ");
    app.see("┌ TODO ");
    app.see("Linked references");
    app.see("- TODO Next time: hold the balance longer");
    app.see("- rest on Sunday #todo and breathe");
    app.gone("45 min morning practice");
    // Change one right there: Down to its box, Enter to write.
    app.key("Down");
    app.key("Enter");
    app.see(" EDIT ");
    app.key("Ctrl+T");
    app.see("- DOING Next time");
    app.see("DOING                  2");
    app.see("TODO                   1");
    app.key("Escape");
    app.see(" NAV ");

    // The four pages can't be renamed.
    app.key("r");
    app.see("Rename page");
    app.type_text(" list");
    app.key("Enter");
    app.see("A task state can't be renamed");
    app.key("Escape");
    app.gone("Rename page");

    // On a short screen the box is not shown.
    app.resize(COLS, 10);
    // The status bar on the new last row: it has drawn at this size.
    app.see(" NAV ");
    app.gone("┌ Tasks ");
    app.resize(COLS, ROWS);
    app.see("┌ Tasks ");

    // Task tracking off, on the options screen: no box and no key, but the
    // words and the pages stay.
    app.key("o");
    app.keys("Down", 8);
    app.see("▸ Task tracking");
    app.key("Enter");
    app.see("Task tracking            no");
    app.key("Escape");
    app.gone("Options");
    app.gone("┌ Tasks ");
    app.see("# TODO");
    // The task key on a block of today only says that tracking is off.
    app.click(&format!("  {page}"));
    app.see("45 min morning practice");
    app.key("Enter");
    app.see(" EDIT ");
    app.key("Ctrl+T");
    app.see("Task tracking is off");
    app.see("- DOING Next time: hold the balance longer");
    // On again: the box is back with its counts.
    app.key("Escape");
    app.see(" NAV ");
    app.key("o");
    app.keys("Down", 8);
    app.see("▸ Task tracking");
    app.key("Enter");
    app.see("Task tracking            yes");
    app.key("Escape");
    app.see("DOING                  2");

    app.finish(
        GRAPH,
        &page,
        "- 45 min morning practice\n\
         - DOING Next time: hold the balance longer\n\
         - DOING sit quietly before practice\n\
         - rest on Sunday #todo and breathe\n\
         - a calm evening, [[DONE]] early to bed\n\
         - todo is not a TODO here",
        &["DOING Next time: hold the balance longer", "┌ Tasks "],
    );
}

/// *Hierarchy*: a `/` puts a page under another. The parent lists its pages,
/// and each of them shows the way up.
#[test]
fn hierarchy() {
    let app = App::create("hierarchy");
    let page = today();
    app.type_text("balance practice: [[Poses/Tree]] and [[Poses/Mountain]]");
    app.key("Enter");
    // Spaces at the ends of a part: one plain name, not under anything.
    app.type_text("then [[breath / calm]]");
    app.key("Enter");
    // Names ignore case: one page, named as it was first written.
    app.type_text("[[Rest]] at noon, [[rest]] at night");
    app.key("Escape");
    app.see(" NAV ");
    app.see("# Poses/Tree");
    app.see("# breath / calm");
    app.see("# Rest");
    assert!(!app.shows("# rest"));
    // Nothing was written in Poses, so it is not a page of its own.
    assert!(!app.shows("# Poses "));

    // A page under another shows the way up in its title. Click a part.
    app.click("# Poses/Tree");
    let (x, y) = app.find("Poses / Tree");
    app.click_at(x, y);
    // The parent shows its pages in a Hierarchy list.
    app.see("┌ Poses ");
    app.see("Hierarchy");
    app.see("  Mountain");
    app.see("  Tree");

    // In NAV, Down walks into the list and Enter opens the row.
    app.key("Down");
    app.key("Enter");
    app.see("┌ Poses / Mountain ");
    // u goes to the parent.
    app.see(" NAV ");
    app.key("u");
    app.gone("┌ Poses / Mountain ");
    app.see("Hierarchy");
    // A click opens a row too.
    app.click("  Tree");
    app.see("┌ Poses / Tree ");
    app.key("u");
    app.see("Hierarchy");
    assert!(!app.stored_pages(GRAPH).contains(&"Poses".to_string()));

    // Write in the parent, and it is kept as a page.
    app.key("Enter");
    app.see(" EDIT ");
    app.type_text("standing poses for a calm start");
    app.see("standing poses for a calm start");
    app.see("# Poses ");
    app.wait_stored(GRAPH, "Poses", "- standing poses for a calm start");
    assert!(app.stored_pages(GRAPH).contains(&"Poses".to_string()));

    app.finish(
        GRAPH,
        &page,
        "- balance practice: [[Poses/Tree]] and [[Poses/Mountain]]\n\
         - then [[breath / calm]]\n\
         - [[Rest]] at noon, [[rest]] at night",
        &["# Poses/Mountain", "# Poses/Tree", "# breath / calm"],
    );
}

/// *Rename and merge*: every link follows the new name and keeps its form. A
/// name that exists asks to merge.
#[test]
fn rename_and_merge() {
    let app = App::create("rename_and_merge");
    let page = today();
    app.type_text("[[Mountain]] first, then #mountain and [[Mountain/Notes]].");
    app.key("Enter");
    app.type_text("evening: [[Tree]] felt steady, #Tree again.");
    app.key("Enter");
    app.type_text("read about [[Tree pose]] before rest");
    app.key("Escape");
    app.see(" NAV ");

    // Open the page, r, type the new name, Enter. The pages under it are
    // renamed too, and the message says how many.
    app.click("# Mountain ");
    app.see("┌ Mountain ─");
    app.key("r");
    app.see("Rename page");
    app.type_text(" pose");
    app.key("Enter");
    app.see("Renamed 2 pages");
    app.see("┌ Mountain pose ");
    app.see("# Mountain pose/Notes");
    app.see("[[Mountain pose]] first");
    // Changing only the case is fine.
    app.key("r");
    app.see("Rename page");
    app.keys("Backspace", "Mountain pose".len());
    app.type_text("Mountain Pose");
    app.key("Enter");
    app.see("┌ Mountain Pose ");
    app.gone("Rename page");

    // The name the page already has is refused.
    app.key("r");
    app.see("Rename page");
    app.key("Enter");
    app.see("That is the current name");
    app.key("Escape");
    app.gone("Rename page");

    // Both Tree pose and Tree have a note of their own.
    app.click("# Tree pose");
    app.see("┌ Tree pose ");
    app.key("Enter");
    app.see(" EDIT ");
    app.type_text("tall and still");
    app.see("tall and still");
    app.key("Escape");
    app.see(" NAV ");
    // Renaming it to a page that exists asks to merge.
    app.click("# Tree   ");
    app.see("┌ Tree ─");
    app.key("Enter");
    app.see(" EDIT ");
    app.type_text("soft gaze, slow breath");
    app.see("soft gaze, slow breath");
    app.key("Escape");
    app.see(" NAV ");
    app.key("r");
    app.see("Rename page");
    app.keys("Backspace", "Tree".len());
    app.type_text("Tree pose");
    app.key("Enter");
    app.see("merge");
    // n cancels.
    app.key("n");
    app.gone("merge");
    app.key("r");
    app.see("Rename page");
    app.keys("Backspace", "Tree".len());
    app.type_text("Tree pose");
    app.key("Enter");
    app.see("merge");
    // y moves this page's blocks to the end of that page.
    app.key("y");
    app.see("┌ Tree pose ");
    app.see("soft gaze, slow breath");
    app.gone("# Tree   ");
    let merged = "- tall and still\n- soft gaze, slow breath";
    app.wait_stored(GRAPH, "Tree pose", merged);
    assert!(!app.stored_pages(GRAPH).contains(&"Tree".to_string()));

    app.finish(
        GRAPH,
        &page,
        "- [[Mountain Pose]] first, then #[[Mountain Pose]] and [[Mountain Pose/Notes]].\n\
         - evening: [[Tree pose]] felt steady, #[[Tree pose]] again.\n\
         - read about [[Tree pose]] before rest",
        &["# Mountain Pose/Notes", "# Tree pose"],
    );
}

/// *When pages disappear*: a page with no text and no references left is
/// removed. The page you are on is checked when you leave it.
#[test]
fn when_pages_disappear() {
    let app = App::create("when_pages_disappear");
    let page = today();
    // A page made and emptied again in the same visit goes without a message.
    app.type_text("[[Evening walk]]");
    app.see("# Evening walk");
    app.key("Ctrl+A");
    app.key("Ctrl+K");
    app.gone("# Evening walk");
    assert!(!app.shows("Removed page"), "{}", app.screen());
    app.type_text("quiet practice today");
    app.key("Enter");
    app.type_text("held [[Tree pose]] with calm breath");
    app.key("Enter");
    app.type_text("rested after [[Mountain pose]]");
    app.see("# Mountain pose");
    // So does an empty journal.
    app.key("Escape");
    app.see(" NAV ");
    app.click(&format!("  {}", day(1)));
    app.see(&format!("┌ {} ", day(1)));
    app.key("Enter");
    app.see(" EDIT ");
    app.type_text("a walk");
    app.wait_stored(GRAPH, &day(1), "- a walk");
    app.key("Ctrl+A");
    app.key("Ctrl+K");
    app.gone("a walk");
    app.key("Escape");
    app.see(" NAV ");
    app.click(&format!("  {page}"));
    app.see("rested after [[Mountain pose]]");
    assert!(!app.shows("Removed page"), "{}", app.screen());
    assert!(!app.stored_pages(GRAPH).contains(&day(1)));
    app.key("Enter");
    app.see(" EDIT ");
    // The last mention of a pose is deleted, and its page goes.
    app.key("Home");
    app.key("Ctrl+K");
    app.see("Removed page \"Mountain pose\": no content, no references");
    app.gone("# Mountain pose");

    // The page you are on stays, even with its last mention emptied.
    app.key("Escape");
    app.see(" NAV ");
    app.click("# Tree pose");
    app.see("┌ Tree pose ");
    app.key("Down");
    app.key("Enter");
    app.see(" EDIT ");
    app.key("Home");
    app.key("Ctrl+K");
    app.gone("held [[Tree pose]]");
    app.wait_stored(GRAPH, "Tree pose", "");
    app.see("# Tree pose");
    assert!(app.stored_pages(GRAPH).contains(&"Tree pose".to_string()));
    // Leave it: now it is checked, and it goes.
    app.key("Escape");
    app.see(" NAV ");
    app.click(&format!("  {page}"));
    app.see("Removed page \"Tree pose\": no content, no references");
    app.gone("# Tree pose");
    assert!(
        app.stored_pages(GRAPH)
            .iter()
            .all(|name| !name.ends_with(" pose"))
    );

    app.finish(
        GRAPH,
        &page,
        "- quiet practice today",
        &["quiet practice today"],
    );
}

/// *Rename and merge*: the names that are not allowed, and two that are.
#[test]
fn names_that_are_refused() {
    let app = App::create("names_that_are_refused");
    let page = today();
    app.type_text("[[Breath]] count and [[Breath/Calm]] evening");
    app.key("Escape");
    app.see(" NAV ");

    // A journal can't be renamed: no box opens.
    app.key("r");
    app.see("Journals can't be renamed");
    assert!(!app.shows("Rename page"), "{}", app.screen());

    // Renaming to a date is refused: the page keeps its name.
    app.click("# Breath ");
    app.see("┌ Breath ─");
    app.key("r");
    app.see("Rename page");
    app.keys("Backspace", "Breath".len());
    app.type_text(&day(3));
    app.key("Enter");
    app.see("A page can't be renamed to a date");
    app.key("Escape");
    app.gone("Rename page");
    app.see("┌ Breath ─");
    assert!(!app.stored_pages(GRAPH).contains(&day(3)));

    // A name the pages under it could not keep.
    app.key("r");
    app.see("Rename page");
    app.keys("Backspace", "Breath".len());
    app.type_text("Rest/");
    app.key("Enter");
    app.see("Pages under it can't keep that name");
    app.key("Escape");
    app.gone("Rename page");
    app.see("┌ Breath ─");

    // A single [ or ] inside a name is fine, and spaces at the ends of the
    // name are dropped.
    app.key("r");
    app.see("Rename page");
    app.keys("Backspace", "Breath".len());
    app.type_text("  Breath [slow] count  ");
    app.key("Enter");
    app.see("Renamed 2 pages");
    app.see("┌ Breath [slow] count ─");
    let pages = app.stored_pages(GRAPH);
    for name in ["Breath [slow] count", "Breath [slow] count/Calm"] {
        assert!(pages.contains(&name.to_string()), "{pages:?}");
    }

    app.finish(
        GRAPH,
        &page,
        "- [[Breath [slow] count]] count and [[Breath [slow] count/Calm]] evening",
        &["count/Calm]] evening"],
    );
}

/// *Rename and merge*: when the pages under a page land on existing pages too,
/// you are asked once for all of them.
#[test]
fn merging_with_pages_under_it() {
    let page = today();
    let pages = [
        ("Breath", "- slow counting"),
        ("Breath/Calm", "- evening breath"),
        ("Breath/Deep", "- morning breath"),
        ("Rest", "- lie still"),
        ("Rest/Calm", "- quiet evening"),
        ("Rest/Deep", "- long pause"),
        (&page, "- [[Breath]], [[Breath/Calm]] and [[Breath/Deep]]"),
    ]
    .map(|(name, blocks)| (name.to_string(), blocks.to_string()));
    let mut app = App::with_pages("merging_with_pages_under_it", &pages);
    app.start();
    app.unlock();
    app.key("Escape");
    app.see(" NAV ");
    app.click("# Breath ");
    app.see("┌ Breath ─");
    app.key("r");
    app.see("Rename page");
    app.keys("Backspace", "Breath".len());
    app.type_text("Rest");
    app.key("Enter");
    app.see("merge");
    // One y answers for all three pairs: no other question follows.
    app.key("y");
    app.see("┌ Rest ─");
    app.gone("merge");
    app.see("# Rest/Deep");
    app.gone("# Breath");
    // This page's blocks went to the end of that page.
    app.wait_stored(GRAPH, "Rest", "- lie still\n- slow counting");
    app.wait_stored(GRAPH, "Rest/Calm", "- quiet evening\n- evening breath");
    app.wait_stored(GRAPH, "Rest/Deep", "- long pause\n- morning breath");
    let stored = app.stored_pages(GRAPH);
    assert!(
        stored.iter().all(|name| !name.starts_with("Breath")),
        "{stored:?}"
    );

    app.finish(
        GRAPH,
        &page,
        "- [[Rest]], [[Rest/Calm]] and [[Rest/Deep]]",
        &["# Rest/Calm", "# Rest/Deep"],
    );
}
