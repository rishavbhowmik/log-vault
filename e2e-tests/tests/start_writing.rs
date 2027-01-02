//! The manual's *Start* and *Writing (EDIT mode)*.

use lv_e2e::{App, GRAPH, PASSWORD, today};

/// *Start*: the first time a database is created, after that it is opened
/// with the password.
#[test]
fn start() {
    let mut app = App::new("start");
    app.start();
    // First time: the screen names the file, and what can't be undone.
    app.see("Create database");
    app.see("journal.db");
    app.see("Your password can't be recovered");
    // Password, the same again, a graph name. Enter after each.
    app.type_text(PASSWORD);
    app.key("Enter");
    app.type_text(PASSWORD);
    app.key("Enter");
    app.type_text(GRAPH);
    app.key("Enter");
    // The editor opens on today's journal, in that graph.
    app.see(" EDIT ");
    app.see(&format!("▶ {}", today()));
    app.see(GRAPH);
    app.type_text("first evening with the journal");
    app.see("first evening with the journal");
    app.quit();

    // After that: Open database. A wrong password is refused and cleared.
    app.start();
    app.see("Open database");
    app.type_text("not the password");
    app.key("Enter");
    app.see("Wrong password, or not a log-vault database");
    app.unlock();
    app.see("first evening with the journal");

    app.finish(
        GRAPH,
        &today(),
        "- first evening with the journal",
        &["first evening with the journal"],
    );
}

/// *Writing*: blocks, lines, levels, joins, undo, and what a pasted text
/// becomes.
#[test]
fn writing() {
    let app = App::create("writing");
    // Enter: a new block. Tab: one level deeper. Shift+Tab: back.
    app.type_text("45 min morning practice");
    app.key("Enter");
    app.key("Tab");
    app.type_text("arrived tired, left calm");
    app.key("Enter");
    app.type_text("breath stayed even");
    // Shift+Enter: a new line in the same block.
    app.key("Shift+Enter");
    app.type_text("until the last balance");
    app.key("Enter");
    app.key("Shift+Tab");
    app.type_text("one thing learned: slow is steady");
    app.see("one thing learned: slow is steady");
    let page = today();
    let written = "- 45 min morning practice\n  \
                   - arrived tired, left calm\n  \
                   - breath stayed even\nuntil the last balance\n\
                   - one thing learned: slow is steady";
    // It saves by itself shortly after the typing stops.
    app.wait_stored(GRAPH, &page, written);

    // Enter in a text breaks the block in two. At the start of one it puts an
    // empty block above.
    app.key("Enter");
    app.type_text("next time");
    for _ in 0..4 {
        app.key("Left");
    }
    app.key("Enter");
    app.see("- time");
    app.key("Ctrl+Z");
    app.see("- next time");
    app.key("Home");
    app.key("Enter");
    app.key("Up");
    app.type_text("above");
    app.see("- above");
    app.see("- next time");
    app.key("Ctrl+Z");
    app.key("Ctrl+Z");
    app.gone("- above");

    // Backspace at the start of a block joins it to the block above. Undo
    // takes the join back, redo makes it again.
    app.key("Home");
    app.key("Backspace");
    app.see("slow is steadynext time");
    app.key("Ctrl+Z");
    app.gone("slow is steadynext time");
    app.key("Ctrl+R");
    app.see("slow is steadynext time");
    app.key("Ctrl+Z");
    app.gone("slow is steadynext time");

    // Ctrl-K deletes to the end of the line.
    app.key("Home");
    app.key("Ctrl+K");
    app.gone("next time");

    // A paste: from the first line that starts with "- ", the rest are
    // blocks.
    app.paste("rest day tomorrow\n- drink water\n- sleep early");
    app.see("- sleep early");

    let all = format!("{written}\n- rest day tomorrow\n- drink water\n- sleep early");
    app.finish(
        GRAPH,
        &page,
        &all,
        &["- sleep early", "until the last balance"],
    );
}

/// *Start*: without a path the program uses its one file at the default place.
/// The keys that move between fields, and the shortest password.
#[test]
fn the_default_place() {
    let mut app = App::new("the_default_place");
    app.use_the_default_place();
    app.start();
    // First time: Create database, and the screen shows the file.
    app.see("Create database");
    app.see("log-vault.db");

    // 7 characters in both password fields are one too few.
    let (short, rest) = PASSWORD.split_at(7);
    app.type_text(short);
    // Tab or the down arrow: the next field.
    app.key("Tab");
    app.key("Down");
    app.type_text("Yo");
    // Shift+Tab or the up arrow: the previous field.
    app.key("Shift+Tab");
    app.type_text(short);
    app.key("Tab");
    app.type_text("g");
    app.key("Up");
    app.key("Down");
    app.type_text("a");
    app.see(GRAPH);
    // All fields are filled, so Enter tries to create. It is refused.
    app.key("Enter");
    app.see("at least 8 characters");
    assert!(!app.database().exists(), "a file was made");

    // The rest of the password, in both fields.
    app.key("Up");
    app.key("Up");
    app.type_text(rest);
    app.key("Down");
    app.type_text(rest);
    app.key("Enter");
    // The file is created and the editor opens on today's journal.
    app.see(" EDIT ");
    app.see(&format!("▶ {}", today()));
    assert!(app.database().exists(), "no file at the default place");
    app.type_text("rest came easily");
    app.see("rest came easily");

    app.finish(GRAPH, &today(), "- rest came easily", &["rest came easily"]);
}

/// *Writing*: the other keys for a new line, joining the block below, a typed
/// "- ", and empty blocks at the end.
#[test]
fn lines_and_joins() {
    let app = App::create("lines_and_joins");
    let page = today();
    // Alt+Enter and Ctrl-J: a new line in the same block.
    app.type_text("breath first");
    app.key("Alt+Enter");
    app.type_text("then balance");
    app.key("Ctrl+J");
    app.type_text("then stillness");
    app.see("then stillness");
    let lines = "- breath first\nthen balance\nthen stillness";
    app.wait_stored(GRAPH, &page, lines);

    // Delete at the end of a block joins the block below to it.
    app.key("Enter");
    app.type_text("Tree pose held");
    app.key("Enter");
    app.type_text("Mountain pose after");
    app.key("Up");
    app.key("End");
    app.key("Delete");
    app.see("Tree pose heldMountain pose after");

    // "- " at the start of a line inside a block makes that line a new block.
    // The cursor is where the two met, so go to the end first.
    app.key("End");
    app.key("Alt+Enter");
    app.type_text("- a quiet close");
    app.see("- a quiet close");

    // Empty blocks at the end of a page are not kept.
    app.key("Enter");
    app.key("Enter");
    app.key("Enter");

    let all = format!("{lines}\n- Tree pose heldMountain pose after\n- a quiet close");
    app.finish(GRAPH, &page, &all, &["then stillness", "- a quiet close"]);
}

/// *Writing*: Enter in an empty nested block goes one level up each time,
/// and starts new blocks again at the top.
#[test]
fn enter_goes_up_from_an_empty_block() {
    let app = App::create("enter_goes_up_from_an_empty_block");
    let page = today();
    app.type_text("standing poses");
    for text in ["balance", "Tree pose", "left foot"] {
        app.key("Enter");
        app.key("Tab");
        app.type_text(text);
    }
    // The first Enter stays on the level, the second one goes up.
    app.keys("Enter", 2);
    app.type_text("Mountain pose");
    app.keys("Enter", 2);
    app.type_text("slow breath");
    let nested = "- standing poses\n  - balance\n    - Tree pose\n      - left foot\n    \
                  - Mountain pose\n  - slow breath";
    app.wait_stored(GRAPH, &page, nested);
    // At the top there is no level left: every Enter is a new block.
    app.keys("Enter", 3);
    app.type_text("evening rest");
    let all = format!("{nested}\n- \n- evening rest");
    app.wait_stored(GRAPH, &page, &all);

    // Each step up is one undo, and can be done again.
    app.key("Enter");
    app.key("Tab");
    app.type_text("lights off");
    app.key("Enter");
    app.key("Tab");
    app.type_text("quiet");
    app.keys("Enter", 3);
    app.keys("Ctrl+Z", 2);
    app.type_text("deep");
    let deep = format!("{all}\n  - lights off\n    - quiet\n    - deep");
    app.wait_stored(GRAPH, &page, &deep);
    app.key("Ctrl+Z");
    app.gone("deep");
    app.key("Enter");
    app.key("Ctrl+Z");
    app.key("Ctrl+R");
    app.type_text("half way");
    let all = format!("{all}\n  - lights off\n    - quiet\n  - half way");
    app.wait_stored(GRAPH, &page, &all);

    app.finish(GRAPH, &page, &all, &["Mountain pose", "- half way"]);
}

/// *Writing*: Enter in an empty block that has blocks after it or under it.
#[test]
fn enter_in_an_empty_block_beside_others() {
    let page = today();
    let text = "- warm up\n  - neck\n  - back\n    - slowly\n    - both sides\n- close";
    let mut app = App::with_pages(
        "enter_in_an_empty_block_beside_others",
        &[(page.clone(), text.to_string())],
    );
    app.start();
    app.unlock();
    app.see("both sides");
    // From the new block at the end up to "neck". A block after it is on the
    // same level: Enter stays there, or that one would end up under it.
    app.keys("Up", 5);
    app.key("End");
    app.keys("Enter", 3);
    app.type_text("arms");
    let text = "- warm up\n  - neck\n  - \n  - \n  - arms\n  - back\n    - slowly\n    \
                - both sides\n- close";
    app.wait_stored(GRAPH, &page, text);

    // The last of its level goes up, and the block after it is untouched.
    app.keys("Down", 3);
    app.key("End");
    app.keys("Enter", 3);
    app.type_text("Tree pose");
    let text = text.replace("\n- close", "\n- Tree pose\n- close");
    app.wait_stored(GRAPH, &page, &text);

    // A block that was emptied goes up too, and its children with it.
    app.keys("Up", 3);
    app.key("End");
    app.keys("Backspace", "back".len());
    app.key("Enter");
    app.type_text("spine");
    let text = text.replace(
        "  - back\n    - slowly\n    - both sides",
        "- spine\n  - slowly\n  - both sides",
    );
    app.wait_stored(GRAPH, &page, &text);
    app.finish(GRAPH, &page, &text, &["- arms", "- spine"]);
}

/// *Writing*: Enter in an empty block, when it is saved in between, held
/// down, pressed right after a suggestion, or in a block with only spaces.
#[test]
fn enter_goes_up_whatever_happens_around_it() {
    let app = App::create("enter_goes_up_whatever_happens_around_it");
    let page = today();
    let down = |texts: &[&str]| {
        for text in texts {
            app.key("Enter");
            app.key("Tab");
            app.type_text(text);
        }
    };
    // It saves by itself after each step.
    app.type_text("morning");
    down(&["breath", "count to four"]);
    for _ in 0..3 {
        app.key("Enter");
        app.pause(1200);
    }
    app.type_text("noon");
    let mut all = "- morning\n  - breath\n    - count to four\n- noon".to_string();
    app.wait_stored(GRAPH, &page, &all);

    // Enter chooses a suggestion first. Only then it makes blocks.
    down(&["short walk", "[[Tree po"]);
    app.see("+ New page");
    app.keys("Enter", 3);
    app.type_text("tea");
    all += "\n  - short walk\n    - [[Tree po]]\n  - tea";
    app.wait_stored(GRAPH, &page, &all);

    // Only spaces are no text. A line break in it is not Enter.
    app.key("Enter");
    app.type_text("   ");
    app.key("Alt+Enter");
    app.key("Enter");
    app.type_text("evening");
    app.wait_for("the last block at the top", |_| {
        let stored = app.stored(GRAPH, &page);
        stored.starts_with(&all) && stored.contains("\n- evening")
    });
    app.key("Ctrl+K");
    all = app.stored(GRAPH, &page);

    // Held down: up to the top, then new blocks. None of them is stored
    // while nothing follows.
    down(&["candle", "music"]);
    app.keys("Enter", 30);
    all += "\n  - candle\n    - music";
    app.wait_stored(GRAPH, &page, &all);
    app.type_text("sleep");
    // 3 of them were the same block, on its way up.
    all += &"\n- ".repeat(27);
    all += "\n- sleep";
    app.wait_stored(GRAPH, &page, &all);
    app.finish(GRAPH, &page, &all, &["- sleep"]);
}

/// *Writing*, *Linked references* and *Block view*: a box shows a part of a
/// page. Enter goes up to the level of its first block, not further.
#[test]
fn enter_goes_up_inside_a_box() {
    let page = today();
    let text = "- plan\n  - ask about [[Tree pose]]\n    - which foot\n  - call home\n- rest";
    let mut app = App::with_pages(
        "enter_goes_up_inside_a_box",
        &[(page.clone(), text.to_string())],
    );
    app.start();
    app.unlock();
    app.see("which foot");
    app.keys("Up", 3);
    app.key("End");
    app.key("Up");
    app.key("Ctrl+B");
    app.gone("call home");
    app.key("Down");
    app.key("End");
    app.keys("Enter", 2);
    app.type_text("ask again");
    app.keys("Enter", 2);
    app.type_text("write it down");
    let text = text.replace(
        "which foot",
        "which foot\n  - ask again\n  - \n  - write it down",
    );
    app.wait_stored(GRAPH, &page, &text);

    // The same in the box of a linked reference.
    app.key("Escape");
    app.see(" NAV ");
    app.click("# Tree pose");
    app.see("Linked references");
    app.click("which foot");
    app.key("End");
    app.keys("Enter", 2);
    app.type_text("in the box");
    let text = text.replace("which foot", "which foot\n  - in the box");
    app.wait_stored(GRAPH, &page, &text);
    app.finish(GRAPH, &page, &text, &["- in the box"]);
}

/// *Writing*: Shift+arrows select inside one block; Ctrl-C copies, Ctrl-X
/// cuts, Ctrl-Y pastes.
#[test]
fn select_copy_cut_paste() {
    let app = App::create("select_copy_cut_paste");
    app.type_text("slow breath");
    app.key("Enter");
    app.type_text("evening rest");
    app.see("evening rest");

    // Select the first word of the second block with Shift+Right, copy it,
    // paste it at the end of that block.
    app.key("Home");
    app.keys("Shift+Right", 7);
    app.key("Ctrl+C");
    app.key("End");
    app.type_text(", more ");
    app.key("Ctrl+Y");
    app.see("evening rest, more evening");

    // Shift+Left selects backwards. Ctrl-X cuts.
    app.keys("Shift+Left", 7);
    app.key("Ctrl+X");
    app.gone("more evening");

    // The selection stays inside one block: Shift+Down on the last row of the
    // first block selects to its end, not into the block below.
    app.key("Up");
    app.key("Home");
    app.key("Shift+Down");
    app.key("Ctrl+X");
    app.gone("slow breath");
    app.see("evening rest, more");
    // What was cut can be pasted elsewhere.
    app.key("Down");
    app.key("End");
    app.key("Ctrl+Y");
    app.see("more slow breath");
    app.key("Up");
    app.type_text("balance came later");
    app.see("balance came later");

    app.finish(
        GRAPH,
        &today(),
        "- balance came later\n- evening rest, more slow breath",
        &["balance came later", "evening rest, more slow breath"],
    );
}

/// *Writing*: `PageUp` and `PageDown` move the cursor a screenful; Ctrl-F turns
/// full screen on and off.
#[test]
fn long_page_and_full_screen() {
    let mut rounds: Vec<String> = (1..=80).map(|n| format!("- round {n:02}")).collect();
    let pages = [
        (today(), rounds.join("\n")),
        ("Tree pose".to_string(), "- stood quietly".to_string()),
    ];
    let mut app = App::with_pages("long_page_and_full_screen", &pages);
    app.start();
    app.unlock();
    // The journal opens at its end, in a new block: one row of the screen
    // that shows no round.
    app.see("round 80");
    let screenful = app.screen().matches("- round ").count() + 1;
    assert!(
        screenful < 40,
        "the page is not long enough:\n{}",
        app.screen()
    );

    // Up one screenful from the new block, which is block 81.
    app.key("PageUp");
    app.key("End");
    let first = 81 - screenful;
    app.type_text(" first");
    app.see(&format!("round {first:02} first"));
    // Up once more, and down again: back on the same block.
    app.key("PageUp");
    app.key("End");
    let second = first - screenful;
    app.type_text(" second");
    app.see(&format!("round {second:02} second"));
    app.key("PageDown");
    app.key("End");
    app.type_text(" again");
    app.see(&format!("round {first:02} first again"));

    // Ctrl-F: full screen, the side columns are gone. Writing goes on.
    app.see("# Tree pose");
    app.key("Ctrl+F");
    app.gone("# Tree pose");
    app.see(" EDIT ");
    app.type_text(" calm");
    app.see("first again calm");
    app.key("Ctrl+F");
    app.see("# Tree pose");

    rounds[first - 1].push_str(" first again calm");
    rounds[second - 1].push_str(" second");
    app.finish(GRAPH, &today(), &rounds.join("\n"), &["round 80"]);
}

/// *Writing*: where the cursor is when a page opens, and undo after going to
/// another page and back.
#[test]
fn where_the_cursor_is_and_undo() {
    let pages = [
        (today(), "- [[Tree pose]] felt steady".to_string()),
        (
            "Tree pose".to_string(),
            "- three slow breaths\n- weight even".to_string(),
        ),
    ];
    let mut app = App::with_pages("where_the_cursor_is_and_undo", &pages);
    app.start();
    app.unlock();
    // A journal opens with the cursor in a new block at its end.
    app.type_text("a quiet evening");
    app.see("a quiet evening");
    app.wait_stored(
        GRAPH,
        &today(),
        "- [[Tree pose]] felt steady\n- a quiet evening",
    );

    // Open the link of the first block, and write on the second block there.
    app.key("Up");
    app.key("Home");
    app.key("Ctrl+]");
    app.see("Open link");
    app.key("Enter");
    app.see("three slow breaths");
    app.key("Down");
    app.key("End");
    app.type_text(" today");
    app.see("weight even today");

    // Ctrl-O: back. The journal was visited, so the cursor is where it was:
    // at the start of the first block.
    app.key("Ctrl+O");
    app.gone("three slow breaths");
    app.type_text("Later: ");
    app.see("Later: ");
    // Undo is kept: first what was just typed, then what was typed before
    // leaving the page.
    app.key("Ctrl+Z");
    app.gone("Later: ");
    app.see("a quiet evening");
    app.key("Ctrl+Z");
    app.gone("a quiet evening");
    app.key("Ctrl+R");
    app.see("a quiet evening");

    // The other page opens where it was left: at the end of its second block.
    app.key("Up");
    app.key("Home");
    app.key("Ctrl+]");
    app.see("Open link");
    app.key("Enter");
    app.see("three slow breaths");
    app.type_text(" and calm");
    app.see("weight even today and calm");
    // Its undo steps are kept too.
    app.key("Ctrl+Z");
    app.gone("and calm");
    app.key("Ctrl+Z");
    app.gone("weight even today");
    app.key("Ctrl+R");
    app.see("weight even today");

    app.finish(
        GRAPH,
        "Tree pose",
        "- three slow breaths\n- weight even today",
        &["a quiet evening"],
    );
}
