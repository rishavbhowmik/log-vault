//! The manual's *Moving around (NAV mode)*, *Search* and *Mouse*.

use chrono::NaiveDate;
use lv_e2e::{App, GRAPH, PASSWORD, day, today};

/// *Moving around*: the three columns, the days, the pages, the Tasks box, the
/// boxes of a page, and writing on a past day.
#[test]
#[allow(clippy::too_many_lines)] // One heading, one story, in order.
fn moving_around_nav_mode() {
    let app = App::create("moving_around_nav_mode");
    // Today: a few pages, more than the pages list can show at once.
    let weeks: Vec<String> = (1..=30).map(|n| format!("[[Week {n:02}]]")).collect();
    let weeks = format!("weeks so far: {}", weeks.join(" "));
    app.type_text(&weeks);
    app.key("Enter");
    app.type_text("calm start, [[Tree pose]] and [[Tree pose/evenings]] done");
    app.see("done");

    // Esc: NAV mode, in the page. Left: the journals. Down: the day before,
    // which opens as you move, written or not.
    app.key("Escape");
    app.see(" NAV ");
    app.key("Left");
    app.key("Down");
    app.see(&format!("▶ {}", day(1)));
    app.key("Down");
    app.see(&format!("▶ {}", day(2)));
    // Up: the day after.
    app.key("Up");
    app.see(&format!("▶ {}", day(1)));

    // Writing on a past day: go down until you reach it, Enter, write.
    app.key("Down");
    app.see(&format!("▶ {}", day(2)));
    app.key("Enter");
    app.see(" EDIT ");
    app.type_text("quiet [[Tree pose]] after the class");
    app.see("after the class");
    // Ctrl-O: the way back, to the day that was open before.
    app.key("Ctrl+O");
    app.see(&format!("▶ {}", day(1)));
    app.wait_stored(GRAPH, &day(2), "- quiet [[Tree pose]] after the class");

    // PageDown / PageUp: a screenful of days (27 rows on this screen).
    app.key("Escape");
    app.see(" NAV ");
    app.key("Left");
    app.key("PageDown");
    app.see(&format!("▶ {}", day(28)));
    app.key("PageUp");
    app.see(&format!("▶ {}", day(1)));
    // A day you leave empty is not kept.
    app.key("Up");
    app.see(&format!("▶ {}", today()));
    let pages = app.stored_pages(GRAPH);
    assert!(!pages.contains(&day(1)), "{pages:?}");
    assert!(!pages.contains(&day(28)), "{pages:?}");

    // Right, Right: the page, then the pages. Down opens the first page.
    app.key("Right");
    app.key("Right");
    app.key("Down");
    app.see("▶ # Tree pose");
    // PageDown: a screenful of pages (21 rows here). Every one is reached.
    app.key("PageDown");
    app.see("▶ # Week 20");
    app.key("PageDown");
    app.see("▶ # Week 30");
    app.key("PageUp");
    app.see("▶ # Week 09");
    app.key("PageUp");
    app.see("▶ # Tree pose ");

    // Up on the first page: into the Tasks box, then from state to state.
    app.key("Up");
    app.see("▶ DONE");
    app.see("┌ DONE ");
    app.key("Up");
    app.see("▶ DOING");
    app.see("┌ DOING ");
    app.key("Down");
    app.see("▶ DONE");
    // Down on DONE goes back to the pages.
    app.key("Down");
    app.see("▶ # Tree pose ");
    app.see("┌ Tree pose ─");

    // Left: the page. Down: from box to box. Own text, the hierarchy list,
    // then each linked reference.
    app.see("Linked references");
    app.key("Left");
    app.key("Down");
    app.see("▶ evenings");
    app.key("Down");
    app.gone("▶ evenings");
    app.key("Down");
    app.key("Up");
    app.key("Down");
    // Enter: write, in the selected box (the second linked reference).
    app.key("Enter");
    app.see(" EDIT ");
    app.key("End");
    app.type_text(", steadier");
    app.see("steadier");
    let written = "- quiet [[Tree pose]] after the class, steadier";
    app.wait_stored(GRAPH, &day(2), written);

    // u: the page this one is under. Tree pose is under none.
    app.key("Escape");
    app.see(" NAV ");
    app.key("u");
    app.see("This page is not under another");
    // Up from the first linked reference: back into the hierarchy list.
    app.key("Up");
    app.key("Up");
    app.see("▶ evenings");
    app.key("Enter");
    app.see("┌ Tree pose / evenings ");
    app.key("u");
    app.see("┌ Tree pose ─");

    // f: search. r: rename. g: graphs. o: options. Esc closes each.
    app.key("f");
    app.see("Type to search page names and text");
    app.key("Escape");
    app.gone("Type to search page names and text");
    app.key("r");
    app.see("Rename");
    app.key("Escape");
    app.gone("Rename");
    app.key("g");
    app.see("+ New graph");
    app.key("Escape");
    app.gone("+ New graph");
    app.key("o");
    app.see("Left click asks to open");
    app.key("Escape");
    app.gone("Left click asks to open");
    // The graphs list left the focus on the journals. Right: the page.
    app.key("Right");
    // Ctrl-F: full screen on, and off.
    app.key("Ctrl+F");
    app.gone("┌ Journals");
    app.key("Ctrl+F");
    app.see("┌ Journals");
    // Esc: write.
    app.key("Escape");
    app.see(" EDIT ");

    app.finish(GRAPH, &day(2), written, &["calm start", "# Tree pose"]);
}

/// *Search*: a reread for "balance" across a week of entries.
#[test]
#[allow(clippy::too_many_lines)] // One heading, one story, in order.
fn search() {
    const ENTRIES: [&str; 7] = [
        "long balance in [[Tree pose]], breath stayed even",
        "short practice, [[evening balance]] felt calm",
        "rest first, then balance with a slow breath",
        "[[morning balance]] before work",
        "wobbly [[balance]], stayed patient",
        "[[balance practice]] with the class",
        "the balance came back after rest",
    ];
    let app = App::create("search");
    // A week of entries: one today, one on each of the six days before.
    app.type_text(ENTRIES[0]);
    for (ago, entry) in (1..).zip(&ENTRIES[1..]) {
        app.key("Escape");
        app.see(" NAV ");
        app.key("Left");
        app.key("Down");
        app.see(&format!("▶ {}", day(ago)));
        app.key("Enter");
        app.see(" EDIT ");
        app.type_text(entry);
        app.wait_stored(GRAPH, &day(ago), &format!("- {entry}"));
    }

    // f in NAV mode. With fewer than 3 letters, only page names are searched.
    app.key("Escape");
    app.see(" NAV ");
    app.key("f");
    app.see("Type to search page names and text");
    app.type_text("ba");
    app.see("Type 3 or more letters to search text");
    // Results update as you type.
    app.type_text("lance");
    app.see("↓ more pages");
    app.see("↓ more text");
    // What matches is highlighted, and the box in the margin marks a result.
    app.see("▶   balance");
    let (x, y) = app.find("balance came");
    assert!(app.cell(x, y).inverse, "{}", app.screen());
    assert!(!app.cell_of("came back").inverse, "{}", app.screen());
    // The name itself comes first, then names that start with it.
    assert!(app.find("balance practice").1 < app.find("evening balance").1);

    // ↓ to "more pages", Enter: the rest of the pages.
    app.keys("Down", 3);
    app.key("Enter");
    app.gone("↓ more pages");
    app.see("▶   morning balance");
    // ↓ to "more text", Enter: the rest of the blocks, one for each day.
    app.keys("Down", 6);
    app.key("Enter");
    app.gone("↓ more text");
    for ago in 0..7 {
        app.see(&day(ago));
    }
    // Esc closes.
    app.key("Escape");
    app.gone("↑↓ choose");

    // Page names: every word, in any order. Enter on a page opens it.
    app.key("f");
    app.type_text("pose tree");
    app.see("▶   Tree pose");
    app.key("Enter");
    app.see("┌ Tree pose ─");
    app.see("Linked references");

    // A journal is found by its date, as written or in words.
    let written = day(3);
    let date = NaiveDate::parse_from_str(&written, "%Y-%m-%d").unwrap();
    let shown = format!("{written}  {}", date.format("%A, %b "));
    for query in [
        written.clone(),
        date.format("%B %-d").to_string(),
        date.format("%-d %b").to_string(),
        date.format("%a").to_string(),
    ] {
        app.key("f");
        app.type_text(&query);
        app.see(&shown);
        app.key("Escape");
        app.gone("↑↓ choose");
    }

    // Only journals with text.
    app.key("f");
    app.type_text(&day(10));
    app.see("No pages found");
    app.key("Escape");
    app.gone("↑↓ choose");

    // Text: every word, in any order. Words side by side come first.
    app.key("f");
    app.type_text("the balance");
    app.see("then balance");
    assert!(app.find("came back").1 < app.find("then balance").1);
    app.key("Escape");
    app.gone("↑↓ choose");

    // Parts of words count. Typos are not matched.
    app.key("f");
    app.type_text("atien");
    app.see("stayed patient");
    app.key("Escape");
    app.gone("↑↓ choose");
    app.key("f");
    app.type_text("balanse");
    app.see("No pages found");
    app.see("No text found");
    app.key("Escape");
    app.gone("↑↓ choose");

    // Enter on a text result: its page, in EDIT, with the cursor at the match.
    app.key("f");
    app.type_text("patient");
    app.see("stayed patient");
    app.key("Enter");
    app.see(" EDIT ");
    app.see(&format!("┌ {} ", day(4)));
    app.type_text("very ");
    app.see("stayed very patient");

    app.finish(
        GRAPH,
        &day(4),
        "- wobbly [[balance]], stayed very patient",
        &["long balance in", "# balance practice"],
    );
}

/// *Mouse*: click, right click and wheel, on everything the manual names.
#[test]
#[allow(clippy::too_many_lines)] // One heading, one story, in order.
fn mouse() {
    let mut app = App::new("mouse");
    app.start();
    app.see("Create database");
    // Click a field to type in it: here in another order than Enter goes.
    for (label, value) in [
        ("Graph", GRAPH),
        ("Confirm", PASSWORD),
        ("Password", PASSWORD),
    ] {
        app.click(label);
        app.type_text(value);
    }
    app.key("Enter");
    app.see(" EDIT ");

    // Click a journal to open it, written or not: yesterday.
    app.click(&day(1));
    app.see(&format!("┌ {} ", day(1)));
    app.type_text("morning class notes");
    app.key("Enter");
    app.key("Tab");
    app.type_text("[[Tree pose]] felt steady, [[Tree pose/evenings]]");
    app.key("Enter");
    app.key("Shift+Tab");
    let weeks: Vec<String> = (1..=30).map(|n| format!("[[Week {n:02}]]")).collect();
    app.type_text(&format!("weeks: {}", weeks.join(" ")));
    app.see("[[Week 30]]");
    app.click(&today());
    app.see(&format!("┌ {} ", today()));
    app.type_text("breath and [[Tree pose]] today");
    app.key("Enter");
    app.type_text("TODO early rest");
    let notes: Vec<String> = (1..=40).map(|n| format!("- calm note {n:02}")).collect();
    app.paste(&notes.join("\n"));
    app.see("calm note 40");

    // The wheel scrolls what is under the pointer. The page:
    app.wheel("calm note 40", "up", 20);
    app.see("TODO early rest");
    app.gone("calm note 40");
    // the journals, from an older day.
    app.click(&day(12));
    app.see(&format!("┌ {} ", day(12)));
    app.wheel(&day(2), "down", 2);
    app.see(&day(32));
    app.gone(&today());
    app.wheel(&day(8), "up", 2);
    app.see(&today());
    // the pages, three rows a step.
    app.wheel("# Week 01", "down", 1);
    app.gone("# TODO");
    app.wheel("# Week 01", "down", 1);
    app.gone("# Week 01");
    app.wheel("# Week 05", "up", 1);
    app.see("# Week 01");
    app.wheel("# Week 01", "up", 1);
    app.see("# TODO");

    // Click a task state to open it, and a journal to come back.
    app.click("  TODO ");
    app.see("┌ TODO ─");
    app.click(&today());
    app.see(&format!("┌ {} ", today()));
    app.wheel("calm note", "up", 20);
    app.see("TODO early rest");

    // Click in the text to put the cursor there.
    let (x, y) = app.find("early rest");
    app.click_at(x, y);
    app.type_text("an ");
    app.see("TODO an early rest");
    // On a link too: nothing opens.
    let (x, y) = app.find("[[Tree pose]] today");
    app.click_at(x, y);
    app.type_text("calm ");
    app.see("breath and calm [[Tree pose]] today");

    // Dragging selects nothing: what is typed next replaces no text.
    let (x, y) = app.find("an early rest");
    app.drag(y, x, x + 8);
    app.type_text("!");
    app.see("TODO !an early rest");
    assert!(!app.cell(x + 4, y).inverse, "{}", app.screen());
    app.key("Backspace");
    app.see("TODO an early rest");

    // Right-click a link: the box of links. A click outside closes it.
    app.right_click("Tree pose]] today");
    app.see("Open link");
    app.click("calm note 20");
    app.gone("Open link");
    // A click on a row of the box opens it. Ctrl-O goes back.
    app.right_click("Tree pose]] today");
    app.click("▸ Tree pose");
    app.see("┌ Tree pose ─");
    app.key("Ctrl+O");
    app.see("an early rest");

    // A terminal that keeps the right click: *Left click asks to open*, on
    // the options screen (the tenth row).
    app.key("Escape");
    app.see(" NAV ");
    app.key("o");
    app.see("Left click asks to open");
    app.keys("Down", 9);
    app.key("Enter");
    app.key("Escape");
    app.gone("Left click asks to open");
    let (x, y) = app.find("[[Tree pose]] today");
    app.click_at(x + 4, y);
    app.see("Open link");
    app.click("▸ Tree pose");
    app.see("┌ Tree pose ─");
    let config = std::fs::read_to_string(app.config_file()).unwrap();
    assert!(config.contains("left_click_asks = true"), "{config}");

    // Click a dim row above a linked block: that block alone.
    app.see("Linked references");
    app.click("morning class notes");
    app.gone("Linked references");
    app.see("felt steady");
    // Click the title of a linked reference: the page it is on.
    app.click("# Tree pose ");
    app.see("Linked references");
    let (x, y) = app.find(&format!("┌ {} ", day(1)));
    app.click_at(x + 3, y);
    app.see("weeks:");

    // Click a row of the hierarchy list, then a part of the title.
    app.click("# Tree pose ");
    app.see("Hierarchy");
    app.click("evenings");
    app.see("┌ Tree pose / evenings ");
    let (x, y) = app.find("Tree pose / evenings");
    app.click_at(x + 2, y);
    app.see("┌ Tree pose ─");

    // Click a block's `- `: that block alone. A click on the box's title goes
    // back to the whole page.
    app.click(&today());
    app.see("breath and calm");
    let (x, y) = app.find("- calm note 20");
    app.click_at(x, y);
    app.gone("calm note 19");
    app.see("calm note 20");
    let (x, y) = app.find(&format!("┌ {} ", today()));
    app.click_at(x + 3, y);
    app.see("calm note 19");

    // The graphs list: click *+ New graph* to name one, and a graph to open it.
    app.key("Escape");
    app.see(" NAV ");
    app.key("g");
    app.see("+ New graph");
    app.click("+ New graph");
    app.type_text("Teaching notes");
    app.key("Enter");
    app.gone("+ New graph");
    app.see("Teaching notes");
    app.key("Escape");
    app.see(" NAV ");
    app.key("g");
    app.see("+ New graph");
    app.click("Yoga");
    app.gone("+ New graph");
    app.see("calm note 20");

    let mut written = vec![
        "- breath and calm [[Tree pose]] today".to_string(),
        "- TODO an early rest".to_string(),
    ];
    written.extend(notes);
    app.finish(
        GRAPH,
        &today(),
        &written.join("\n"),
        &["calm note 40", "# Tree pose"],
    );
}

/// Today with 30 linked pages and 40 notes, the cursor in the last one.
fn a_long_day(name: &str) -> (App, String) {
    let app = App::create(name);
    let weeks: Vec<String> = (1..=30).map(|n| format!("[[Week {n:02}]]")).collect();
    let notes: Vec<String> = (1..=40).map(|n| format!("- calm note {n:02}")).collect();
    let written = format!("- weeks: {}\n{}", weeks.join(" "), notes.join("\n"));
    app.paste(written.trim_start_matches("- "));
    app.see("calm note 40");
    app.see("# Week 01");
    app.wait_stored(GRAPH, &today(), &written);
    (app, written)
}

/// *Mouse*: the wheel scrolls the journals, also away from the open day, and
/// they stay there.
#[test]
fn the_wheel_scrolls_past_the_open_day() {
    let (app, written) = a_long_day("the_wheel_scrolls_past_the_open_day");
    app.wheel(&day(5), "down", 3);
    app.see(&day(32));
    app.gone(&format!("▶ {}", today()));
    // The pages list is read again.
    app.wheel("# Week 01", "down", 1);
    app.gone("# Week 01");
    assert!(
        app.shows(&day(32)),
        "the journals moved\n\n{}",
        app.screen()
    );
    app.finish(GRAPH, &today(), &written, &["calm note 40"]);
}

/// *Mouse*: the wheel scrolls what is under the pointer, and nothing else.
#[test]
fn the_wheel_leaves_the_page_alone() {
    let (app, written) = a_long_day("the_wheel_leaves_the_page_alone");
    app.wheel("calm note 40", "up", 20);
    app.see("weeks: ");
    app.wheel("# Week 01", "down", 1);
    app.gone("# Week 01");
    assert!(app.shows("weeks: "), "the page moved\n\n{}", app.screen());
    app.finish(GRAPH, &today(), &written, &["calm note 40"]);
}

/// *Mouse*: every step of the wheel counts, however fast it is turned.
#[test]
fn every_step_of_the_wheel_counts() {
    let app = App::create("every_step_of_the_wheel_counts");
    let weeks: Vec<String> = (1..=40).map(|n| format!("[[Week {n:02}]]")).collect();
    let written = format!("weeks: {}", weeks.join(" "));
    app.type_text(&written);
    app.see("# Week 15");
    // Three rows a step: far enough for the last week.
    app.wheel("# Week 05", "down", 12);
    app.see("# Week 40");
    app.finish(GRAPH, &today(), &format!("- {written}"), &["# Week 01"]);
}

/// *Moving around*: `↓` in the journals is the day before, each time.
#[test]
fn every_arrow_moves_a_day() {
    let app = App::create("every_arrow_moves_a_day");
    app.key("Escape");
    app.see(" NAV ");
    app.key("Left");
    app.keys("Down", 5);
    app.see(&format!("▶ {}", day(5)));
    app.finish(GRAPH, &today(), "", &[" EDIT "]);
}

/// *Writing*: what is typed right after `Ctrl-O` goes into the page it leads
/// to.
#[test]
fn nothing_typed_is_lost_on_the_way_back() {
    let app = App::create("nothing_typed_is_lost_on_the_way_back");
    app.type_text("calm start with [[Tree pose]]");
    app.see("# Tree pose");
    app.key("Ctrl+]");
    app.see("Open link");
    app.key("Enter");
    app.see("┌ Tree pose ─");
    app.key("Ctrl+O");
    app.type_text(" and rest");
    app.see("[[Tree pose]] and rest");
    let written = "- calm start with [[Tree pose]] and rest";
    app.finish(GRAPH, &today(), written, &["and rest"]);
}

/// *Editor*: the bottom bar, open and closed, and the messages above it.
#[test]
fn the_bottom_bar() {
    let app = App::create("the_bottom_bar");
    let last = |app: &App| {
        let screen = app.screen();
        screen.lines().last().unwrap_or_default().trim().to_string()
    };
    // The mode, the graph, and how to get to the shortcuts.
    app.type_text("calm start. then rest.");
    app.see("calm start. then rest.");
    let bar = last(&app);
    assert!(bar.starts_with("EDIT │ Yoga │ Enter new block"), "{bar}");
    assert!(bar.ends_with("│ Esc then f search"), "{bar}");
    app.key("Escape");
    app.see("h shortcuts");
    app.gone("rename");
    // What to do next, in each column.
    app.key("Left");
    app.see("│ ↑↓ choose a day · Enter edit");
    app.see("│ f search │ h shortcuts");
    app.key("Right");
    app.see("│ Enter edit · ←→ lists");

    // `h` opens it: the shortcuts of NAV mode, then those of EDIT mode.
    app.key("h");
    app.see("h hide");
    app.see("f search");
    app.see("r rename");
    app.see("^Q quit");
    app.key("Enter");
    app.see("Shift-Enter new line");
    app.see("^Z undo");
    app.see("^Q quit");
    app.key("Escape");
    app.see("h hide");
    app.key("h");
    app.see("h shortcuts");
    app.gone("^Q quit");
    // The same key in the graphs list, where `f` needs Esc first.
    app.key("g");
    app.see("│ Esc then f search │ h shortcuts");
    app.key("h");
    app.see("h hide");
    app.see("^Q quit");
    app.key("h");
    app.see("h shortcuts");
    app.key("Escape");
    app.see("↑↓ choose a day");
    app.key("Right");
    app.see("Enter edit · ←→ lists");

    // A message is in a box above the bar, which stays as it is.
    app.key("u");
    app.see("This page is not under another");
    assert!(
        last(&app).starts_with("NAV │ Yoga │ Enter edit"),
        "{}",
        app.screen()
    );

    app.finish(GRAPH, &today(), "- calm start. then rest.", &["then rest."]);
}

/// *Search*: a few results at a time, a long block cut around its first
/// match, and the match highlighted.
#[test]
fn more_results_and_long_blocks() {
    // Ten pages named for balance, thirteen days that write of it, and one
    // long entry about stillness.
    let mut pages: Vec<(String, String)> = (1..=10)
        .map(|n| (format!("Balance {n:02}"), "- rest".to_string()))
        .collect();
    pages.extend((1..=13).map(|ago| (day(ago), format!("- calm balance {ago:02}"))));
    let breaths = |from: u32, to: u32| {
        let words: Vec<String> = (from..=to).map(|n| format!("breath{n:03}")).collect();
        words.join(" ")
    };
    let long = format!(
        "- {} stillness {} stillness {}",
        breaths(1, 75),
        breaths(76, 140),
        breaths(141, 150)
    );
    pages.push((day(20), long.clone()));
    let mut app = App::with_pages("more_results_and_long_blocks", &pages);
    app.start();
    app.unlock();
    // A tall window, so every result has room.
    app.resize(100, 80);
    app.key("Escape");
    app.see(" NAV ");
    app.key("f");
    app.type_text("balance");
    app.see("↓ more pages");
    app.see("↓ more text");
    let pages_shown = |app: &App| app.screen().matches("Balance ").count();
    let texts_shown = |app: &App| app.screen().matches("calm balance").count();
    assert_eq!(pages_shown(&app), 3, "{}", app.screen());
    assert_eq!(texts_shown(&app), 5, "{}", app.screen());

    // What matches is highlighted, in a page name and in a block.
    let (x, y) = app.find("Balance 02");
    assert!(app.cell(x, y).inverse, "{}", app.screen());
    assert!(!app.cell(x + 8, y).inverse, "{}", app.screen());
    let (x, y) = app.find("calm balance");
    assert!(app.cell(x + 5, y).inverse, "{}", app.screen());
    assert!(!app.cell(x, y).inverse, "{}", app.screen());

    // Enter on "more pages": 3 more pages, each time.
    app.keys("Down", 3);
    app.see("▶   ↓ more pages");
    app.key("Enter");
    app.see("Balance 06");
    assert_eq!(pages_shown(&app), 6, "{}", app.screen());
    assert_eq!(texts_shown(&app), 5, "{}", app.screen());
    app.see("▶   Balance 04");
    app.keys("Down", 3);
    app.see("▶   ↓ more pages");
    app.key("Enter");
    app.see("Balance 09");
    assert_eq!(pages_shown(&app), 9, "{}", app.screen());

    // Enter on "more text": 5 more text results, then the rest.
    app.see("▶   Balance 07");
    app.keys("Down", 9);
    app.see("▶   ↓ more text");
    app.key("Enter");
    app.see("calm balance 10");
    assert_eq!(texts_shown(&app), 10, "{}", app.screen());
    assert_eq!(pages_shown(&app), 9, "{}", app.screen());
    app.keys("Down", 5);
    app.see("▶   ↓ more text");
    app.key("Enter");
    app.see("calm balance 13");
    app.gone("↓ more text");
    assert_eq!(texts_shown(&app), 13, "{}", app.screen());
    app.key("Escape");
    app.gone("↑↓ choose");

    // A long block: 3 rows of it, around the first match, which is
    // highlighted.
    app.key("f");
    app.type_text("stillness");
    app.see("breath075 stillness breath076");
    let screen = app.screen();
    let rows = screen.lines().filter(|row| row.contains("breath")).count();
    assert_eq!(rows, 3, "{screen}");
    assert!(!app.shows("breath001"), "{screen}");
    assert!(!app.shows("breath141"), "{screen}");
    let (x, y) = app.find("stillness breath076");
    assert!(app.cell(x, y).inverse, "{}", app.screen());
    assert!(!app.cell(x + 10, y).inverse, "{}", app.screen());
    app.key("Escape");
    app.gone("↑↓ choose");

    app.finish(GRAPH, &day(20), &long, &[" EDIT "]);
}
