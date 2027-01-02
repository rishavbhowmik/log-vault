//! The manual's *Suggestions while typing a link*, *Links to pages and
//! blocks*, *Linked references* and *Block view*.

use lv_e2e::{App, GRAPH, day, today};

/// Writing on a past day, and back: `Esc`, `←`, `↑` or `↓` until the day,
/// `Enter`. `from` and `to` are days before today.
fn go_to_day(app: &App, from: i64, to: i64) {
    app.key("Escape");
    app.see(" NAV ");
    app.key("Left");
    for days in 1..=(to - from).abs() {
        let next = from + days * (to - from).signum();
        app.key(if to > from { "Down" } else { "Up" });
        app.see(&format!("▶ {}", day(next)));
    }
    app.key("Enter");
    app.see(" EDIT ");
}

/// *Suggestions while typing a link*: names are offered for `[[` and `#`,
/// chosen with the keys, or left as typed.
#[test]
fn suggestions_while_typing_a_link() {
    let app = App::create("suggestions_while_typing_a_link");
    let page = today();
    // Two new pages. `+ New page` keeps what was typed and closes `[[name`.
    // While the list is open, Enter chooses: no new block.
    app.type_text("[[Tree pose");
    app.see("+ New page");
    app.key("Enter");
    app.type_text(" and [[Mountain pose");
    app.see("+ New page");
    app.key("Enter");
    app.type_text(" felt steady");
    let first = "- [[Tree pose]] and [[Mountain pose]] felt steady";
    app.wait_stored(GRAPH, &page, first);

    // The list narrows as the name is typed.
    app.key("Enter");
    app.type_text("[[pose");
    app.see("│▶ Tree pose");
    app.see("│  Mountain pose");
    app.type_text("[[Mou");
    app.see("│▶ Mountain pose");
    app.gone("│  Tree pose");
    // Esc closes the list and keeps the text. A second Esc leaves EDIT.
    app.key("Escape");
    app.gone("│▶ Mountain pose");
    app.see("[[pose[[Mou");
    app.see(" EDIT ");
    app.key("Escape");
    app.see(" NAV ");
    app.key("Enter");
    app.see(" EDIT ");
    app.key("Ctrl+A");
    app.key("Ctrl+K");
    app.gone("[[pose[[Mou");

    // ↑↓ choose, Tab writes the chosen link.
    app.type_text("[[pose");
    app.see("│▶ Tree pose");
    app.key("Down");
    app.see("│▶ Mountain pose");
    app.key("Up");
    app.see("│▶ Tree pose");
    app.key("Down");
    app.see("│▶ Mountain pose");
    app.key("Tab");
    app.see("- [[Mountain pose]]");

    // A tag: `#` and a new name, then the same name offered by its start.
    app.type_text(" with #breath");
    app.see("+ New page");
    app.key("Enter");
    app.type_text(" and #balance");
    app.see("+ New page");
    app.key("Enter");
    // Anything else keeps typing.
    app.type_text(" in mind");
    let second = "- [[Mountain pose]] with #breath and #balance in mind";
    app.wait_stored(GRAPH, &page, &format!("{first}\n{second}"));
    app.key("Enter");
    app.type_text("slow #brea");
    app.see("│▶ breath");
    app.key("Enter");
    app.see("slow #breath");
    // A name with spaces becomes `#[[..]]` as a tag.
    app.type_text(" #Tree");
    app.see("│▶ Tree pose");
    app.key("Enter");
    app.see("slow #breath #[[Tree pose]]");

    // With no name typed yet: the pages opened last.
    app.key("Ctrl+]");
    app.see("Open link");
    app.key("Down");
    app.key("Enter");
    app.see("┌ Tree pose");
    app.key("Ctrl+O");
    app.gone("┌ Tree pose");
    app.type_text(" [[");
    app.see("│▶ Tree pose");
    app.key("Enter");
    app.see("#[[Tree pose]] [[Tree pose]]");

    let all = format!("{first}\n{second}\n- slow #breath #[[Tree pose]] [[Tree pose]]");
    app.finish(GRAPH, &page, &all, &["felt steady", "# Mountain pose"]);
}

/// *Links to pages and blocks*: `((`, a copied reference, a web address, and
/// the box *Open link*.
#[test]
#[allow(clippy::too_many_lines)] // One story, told in the manual's order.
fn links_to_pages_and_blocks() {
    let app = App::create("links_to_pages_and_blocks");
    let page = today();
    let thursday = day(2);
    // The block to come back to, two days ago. It has four lines.
    go_to_day(&app, 0, 2);
    app.type_text("Tree pose: a wobble, then slow breath");
    app.key("Shift+Enter");
    app.type_text("balance returned on the second try");
    app.key("Shift+Enter");
    app.type_text("rested before the next round");
    app.key("Shift+Enter");
    app.type_text("calm by the end");
    let wobble = "- Tree pose: a wobble, then slow breath\nbalance returned on the second try\n\
                  rested before the next round\ncalm by the end";
    app.wait_stored(GRAPH, &thursday, wobble);
    go_to_day(&app, 2, 0);

    // `((` and words of the block: a list of blocks, each with its page.
    app.type_text("Same wobble as last Thursday ((wob");
    app.see("▶ Tree pose: a wobble, then slow breath");
    app.see(&format!("{thursday}│"));
    // Esc closes the list, typing opens it again, Tab writes the link.
    app.key("Escape");
    app.gone("▶ Tree pose: a wobble");
    app.type_text("b");
    app.see("▶ Tree pose: a wobble");
    app.key("Tab");
    // While writing in the block the link is `((id))`; Esc turns it into the
    // first line of the block, underlined.
    app.see("Thursday ((");
    app.gone("Tree pose: a wobble");
    app.key("Escape");
    app.see("Tree pose: a wobble, then slow breath");
    app.gone("Thursday ((");
    assert!(app.cell_of("Tree pose: a wobble").underline);
    app.key("Enter");
    app.see(" EDIT ");

    // The teacher's video, a web address, on a new line of the same block.
    let video = "https://example.org/tree-pose";
    app.key("Shift+Enter");
    app.type_text("teacher's video https://example.org/tree-pose");
    app.see(video);

    // Right click on a link: the box, with that link chosen.
    app.right_click(video);
    app.see("Open link");
    app.see("▸ https://example.org/tree-pose");
    // It has every link of the block, with 3 rows of the linked block.
    app.see("rested before the next round");
    app.gone("calm by the end");
    // ↑↓ or the wheel choose.
    app.key("Up");
    app.see("▸ Tree pose: a wobble");
    app.wheel("Open link", "down", 1);
    app.see("▸ https://example.org/tree-pose");
    app.key("Enter");
    app.gone("Open link");
    app.wait_opened(&[video]);

    // c copies a web address instead. On a page or a block it does nothing.
    app.key("Ctrl+]");
    app.see("▸ https://example.org/tree-pose");
    app.see("Enter open in browser · c copy");
    app.key("Up");
    app.see("▸ Tree pose: a wobble");
    app.gone("c copy");
    app.key("c");
    app.key("Down");
    app.see("▸ https://example.org/tree-pose");
    assert_eq!(app.copied(), "");
    app.key("c");
    app.gone("Open link");
    app.see("Copied the address");
    assert_eq!(app.copied(), video);

    // Ctrl-] anywhere in the block, with the link under the cursor chosen.
    // Esc stays.
    app.key("Ctrl+]");
    app.see("▸ https://example.org/tree-pose");
    app.key("Escape");
    app.gone("Open link");

    // Enter on the linked block opens it alone, Ctrl-O goes back.
    app.key("Up");
    app.key("Ctrl+]");
    app.see("▸ Tree pose: a wobble");
    app.key("Enter");
    app.see(&format!("┌ {thursday}"));
    app.see("calm by the end");
    app.key("Ctrl+O");
    app.see(&format!("┌ {page}"));
    app.gone("calm by the end");

    // A click outside the box stays. A click on a row opens it.
    app.right_click(video);
    app.see("Open link");
    app.click("Journals");
    app.gone("Open link");
    app.right_click(video);
    app.see("Open link");
    app.click("▸ https");
    app.gone("Open link");
    app.wait_opened(&[video, video]);

    // Or copy the link from its block: Ctrl-C with nothing selected, then
    // Ctrl-Y where it is wanted.
    app.click(video);
    app.key("End");
    app.key("Enter");
    app.type_text("rest came easily");
    app.key("Ctrl+C");
    app.see("Copied a reference to this block");
    app.key("Enter");
    app.type_text("once more: ");
    app.key("Ctrl+Y");
    app.see("once more: ((");
    app.key("Escape");
    app.see(" NAV ");
    app.gone("once more: ((");
    assert!(app.cell_of("      rest came easily").underline);

    // If that block is deleted, `((id))` is shown dim, as an empty day is.
    app.key("Enter");
    app.see(" EDIT ");
    app.key("Up");
    app.key("Ctrl+A");
    app.key("Ctrl+K");
    app.key("Backspace");
    app.gone("rest came easily");
    app.key("Escape");
    app.see(" NAV ");
    app.see("once more: ((");
    let dim = app.cell_of(&day(10)).fg;
    assert_eq!(app.cell_of("((").fg, dim);

    // Your own words for a link: only they are shown, until you write there.
    app.key("Enter");
    app.see(" EDIT ");
    app.key("End");
    app.key("Enter");
    app.type_text("ask [my teacher]((slow");
    app.see("▶ Tree pose: a wobble");
    for _ in 0.."slow".len() {
        app.key("Backspace");
    }
    app.type_text("Mountain pose)) again");
    app.see("[my teacher]((Mountain pose))");
    app.key("Escape");
    app.see("ask my teacher again");
    assert!(app.cell_of("my teacher").underline);
    app.right_click("my teacher");
    app.see("▸ Mountain pose");
    app.key("Escape");
    app.gone("Open link");

    // Both ids were made by the program: take them from the file.
    let stored = app.stored(GRAPH, &page);
    let id = |after: &str| {
        let start = stored.find(after).expect(after) + after.len();
        stored[start..start + 40].to_string()
    };
    let all = format!(
        "- Same wobble as last Thursday {}\nteacher's video {video}\n\
         - ask [my teacher]((Mountain pose)) again\n- once more: {}",
        id("Thursday "),
        id("once more: "),
    );
    app.finish(
        GRAPH,
        &page,
        &all,
        &[
            "Same wobble as last Thursday",
            "teacher's video",
            "ask my teacher again",
        ],
    );
}

/// *Linked references*: a page shows every block that names it, under the
/// page it is on, and that is where an edit goes.
#[test]
fn linked_references() {
    let app = App::create("linked_references");
    let page = today();
    let (yesterday, before) = (day(1), day(2));
    // Three days name *Tree pose*. On the oldest one the block is nested.
    go_to_day(&app, 0, 2);
    app.type_text("morning class");
    app.key("Enter");
    app.key("Tab");
    app.type_text("[[Tree pose]] held with a calm breath");
    let oldest = "- morning class\n  - [[Tree pose]] held with a calm breath";
    app.wait_stored(GRAPH, &before, oldest);
    go_to_day(&app, 2, 1);
    app.type_text("[[Tree pose]] again, less wobble");
    app.wait_stored(GRAPH, &yesterday, "- [[Tree pose]] again, less wobble");
    go_to_day(&app, 1, 0);
    app.type_text("[[Tree pose]] before rest");
    app.wait_stored(GRAPH, &page, "- [[Tree pose]] before rest");

    // Open *Tree pose*: its own text first, then one box for each block that
    // names it, titled with its page, newest day first.
    app.key("Ctrl+]");
    app.see("Open link");
    app.key("Enter");
    app.see("┌ Tree pose");
    app.see("Linked references");
    app.see(&format!("┌ {before}"));
    let rows = [
        app.find("┌ Tree pose").1,
        app.find(&format!("┌ {page}")).1,
        app.find(&format!("┌ {yesterday}")).1,
        app.find(&format!("┌ {before}")).1,
    ];
    assert!(rows.is_sorted(), "{}", app.screen());
    // The block above a nested one is there to read, dim.
    let dim = app.cell_of(&day(10)).fg;
    assert_eq!(app.cell_of("morning class").fg, dim);

    app.type_text("notes on this pose");
    app.see("notes on this pose");
    // ↓ on the last line moves into the next box, ↑ on the first moves back.
    app.key("Down");
    app.key("End");
    app.type_text(" and sleep");
    app.see("before rest and sleep");
    app.key("Up");
    app.key("End");
    app.type_text(", kept short");
    app.see("notes on this pose, kept short");
    // The dim row is skipped: ↓ goes from box to box.
    app.keys("Down", 3);
    app.key("End");
    app.type_text(" and rest");
    app.see("calm breath and rest");
    // An edit changes the page the block is on.
    let oldest = format!("{oldest} and rest");
    app.wait_stored(GRAPH, &before, &oldest);
    app.wait_stored(GRAPH, &page, "- [[Tree pose]] before rest and sleep");

    // Empty a box: it stays, and undo brings the text back.
    app.key("Up");
    app.key("Ctrl+A");
    app.key("Ctrl+K");
    app.gone("less wobble");
    app.see(&format!("┌ {yesterday}"));
    app.key("Ctrl+Z");
    app.see("less wobble");
    // Empty it and leave: the block is deleted from its day.
    app.key("Ctrl+A");
    app.key("Ctrl+K");
    app.gone("less wobble");
    app.key("Ctrl+O");
    app.gone("┌ Tree pose");
    app.wait_stored(GRAPH, &yesterday, "");

    app.finish(
        GRAPH,
        &before,
        &oldest,
        &["before rest and sleep", "# Tree pose"],
    );
}

/// *Block view*: one block alone, with the blocks above it dim on top.
#[test]
fn block_view() {
    let app = App::create("block_view");
    let page = today();
    // A long entry.
    app.type_text("45 min morning practice");
    app.key("Enter");
    app.key("Tab");
    app.type_text("breath stayed even");
    app.key("Enter");
    app.key("Tab");
    app.type_text("counted a slow four");
    app.key("Enter");
    app.key("Shift+Tab");
    app.type_text("balance came back");
    app.key("Enter");
    app.key("Shift+Tab");
    app.type_text("rest day tomorrow");
    app.see("rest day tomorrow");

    // Ctrl-B: the block with the cursor alone, with the blocks under it.
    app.key("Up");
    app.key("Up");
    app.key("Up");
    app.key("Ctrl+B");
    app.gone("rest day tomorrow");
    app.see("counted a slow four");
    app.gone("balance came back");
    let dim = app.cell_of(&day(10)).fg;
    assert_eq!(app.cell_of("45 min morning practice").fg, dim);
    // What is changed is saved into the block's page.
    app.key("End");
    app.type_text(" all along");
    app.see("breath stayed even all along");

    // A click on a dim row above: that block alone.
    app.click("45 min morning practice");
    app.see("balance came back");
    app.gone("rest day tomorrow");
    // A click on a block's `- `.
    let (x, y) = app.find("- counted a slow four");
    app.click_at(x, y);
    app.gone("balance came back");
    app.see("counted a slow four");
    // `u` in NAV: one level out, to the parent block.
    app.key("Escape");
    app.see(" NAV ");
    // Its row has a `- ` once it is the open block, not a dim row above.
    app.key("u");
    app.see("- breath stayed even all along");
    app.gone("balance came back");
    app.key("u");
    app.see("- 45 min morning practice");
    app.see("balance came back");
    app.gone("rest day tomorrow");
    // From a top-level block: the whole page.
    app.key("u");
    app.see("rest day tomorrow");

    // A click on the box's title: the whole page, the cursor in that block.
    let (x, y) = app.find("- balance came back");
    app.click_at(x, y);
    app.gone("rest day tomorrow");
    let (x, y) = app.find(&format!("┌ {page}"));
    app.click_at(x + 3, y);
    app.see("rest day tomorrow");

    // Ctrl-O in EDIT: back to where the first block view was opened from.
    app.key("Ctrl+B");
    app.gone("rest day tomorrow");
    app.gone("counted a slow four");
    app.key("Ctrl+O");
    app.see("rest day tomorrow");

    // An empty block can't be opened.
    app.click("rest day tomorrow");
    app.key("End");
    app.key("Enter");
    app.key("Ctrl+B");
    app.see("An empty block can't be opened");

    // Empty the block and leave: it is deleted from its page.
    app.key("Up");
    app.key("Ctrl+B");
    app.gone("balance came back");
    app.key("End");
    app.key("Ctrl+A");
    app.key("Ctrl+K");
    app.gone("rest day tomorrow");
    app.key("Ctrl+O");
    app.see("balance came back");

    let all = "- 45 min morning practice\n  \
               - breath stayed even all along\n    \
               - counted a slow four\n  \
               - balance came back";
    app.finish(
        GRAPH,
        &page,
        all,
        &["balance came back", "breath stayed even all along"],
    );
}

/// The names in the list of suggestions, top to bottom, `+ New page` too.
fn offered(app: &App) -> Vec<String> {
    let (x, y) = app.find("+ New page");
    // The box's left edge is three columns before a name.
    let left = usize::from(x) - 3;
    let screen = app.screen();
    let rows: Vec<&str> = screen.lines().collect();
    let in_box = |row: &&&str| row.chars().nth(left) == Some('│');
    let name = |row: &&str| {
        let inside: String = row
            .chars()
            .skip(left + 3)
            .take_while(|c| *c != '│')
            .collect();
        inside.trim().to_string()
    };
    let y = usize::from(y);
    let above = rows[..y].iter().rev().take_while(in_box).count();
    let below = rows[y..].iter().take_while(in_box).count();
    rows[y - above..y + below].iter().map(name).collect()
}

/// *Suggestions while typing a link*: which names are offered, and in what
/// order.
#[test]
fn which_names_are_offered() {
    let (yesterday, before) = (day(1), day(2));
    // Seven pages with "rest" in the name, two with "20", and two journals,
    // whose names start with "20".
    let names = [
        "A long slow evening of rest",
        "Restful evening practice",
        "Evening rest notes",
        "Rest day",
        "Deep rest",
        "Slow time to rest",
        "Rest and breath",
        "20 slow counts",
        "Class of 2026",
        yesterday.as_str(),
        before.as_str(),
    ];
    let pages: Vec<(String, String)> = names
        .iter()
        .map(|name| ((*name).to_string(), "- calm".to_string()))
        .collect();
    let mut app = App::with_pages("which_names_are_offered", &pages);
    app.start();
    app.unlock();
    let page = today();

    // Journals come after the pages, and `+ New page` after them.
    app.type_text("[[20");
    app.see("Class of 2026");
    app.see(&yesterday);
    app.see("+ New page");
    let list = offered(&app);
    assert_eq!(list[..2], ["20 slow counts", "Class of 2026"], "{list:?}");
    assert_eq!(list.last().unwrap(), "+ New page", "{list:?}");
    let journals = &list[2..list.len() - 1];
    assert!(journals.contains(&yesterday), "{list:?}");
    assert!(journals.contains(&before), "{list:?}");
    let is_journal = |name: &String| name.len() == 10 && name.starts_with("20");
    assert!(journals.iter().all(is_journal), "{list:?}");
    app.key("Escape");
    app.gone("+ New page");
    app.key("Ctrl+A");
    app.key("Ctrl+K");
    app.gone("[[20");

    // Up to 6 names: those that start with what was typed first, then the
    // others, shorter names first in both.
    app.type_text("[[rest");
    app.see("Slow time to rest");
    app.see("+ New page");
    assert_eq!(
        offered(&app),
        [
            "Rest day",
            "Rest and breath",
            "Restful evening practice",
            "Deep rest",
            "Slow time to rest",
            "Evening rest notes",
            "+ New page",
        ]
    );
    app.key("Enter");
    app.see("[[Rest day]]");

    app.finish(GRAPH, &page, "- [[Rest day]]", &["[[Rest day]]"]);
}
