//! The manual's *Options*, *Config file*, *Cmd+Z on a Mac* and *If something
//! goes wrong*.

use lv_e2e::{App, GRAPH, PASSWORD, today};

/// The create form: the password, the same again, a graph name.
fn create_database(app: &App) {
    app.see("Create database");
    for field in [PASSWORD, PASSWORD, GRAPH] {
        app.type_text(field);
        app.key("Enter");
    }
    app.see(" EDIT ");
}

/// `o` in NAV mode, then `↓` to the setting.
fn option(app: &App, downs: usize, name: &str) {
    app.key("o");
    app.see(" Options ");
    app.keys("Down", downs);
    app.see(&format!("▸ {name}"));
}

fn close_options(app: &App) {
    app.key("Escape");
    app.gone(" Options ");
}

fn config_text(app: &App) -> String {
    std::fs::read_to_string(app.config_file()).unwrap_or_default()
}

/// *Options*: settings are changed in place, work at once and are written to
/// the config file.
#[test]
fn options() {
    let app = App::create("options");
    app.type_text("sit quietly for five breaths");
    app.see("sit quietly for five breaths");
    app.see(" Tasks ");

    // Esc, then o. Task tracking off with Enter: the box goes at once.
    app.key("Escape");
    app.see(" NAV ");
    option(&app, 8, "Task tracking");
    app.see("Task tracking            yes");
    app.key("Enter");
    app.see("Task tracking            no");
    app.see("config.toml updated");
    close_options(&app);
    app.gone(" Tasks ");
    assert!(config_text(&app).contains("enabled = false"));
    app.key("Enter");
    app.see(" EDIT ");
    app.key("Ctrl+T");
    app.see("Task tracking is off");

    // On again, this time with the → key.
    app.key("Escape");
    app.see(" NAV ");
    option(&app, 8, "Task tracking");
    app.key("Right");
    app.see("Task tracking            yes");

    // A key: Enter, then the new key. The task key becomes Alt-D.
    app.keys("Down", 7);
    app.see("▸ Task key");
    app.key("Enter");
    app.see("press a key…");
    app.key("Alt+d");
    app.see("Task key                 Alt-D");

    // The search key is one plain letter.
    app.keys("Down", 4);
    app.see("▸ Search key");
    app.key("Enter");
    app.see("press a key…");
    app.key("s");
    app.see("Search key               s");
    close_options(&app);
    app.see(" Tasks ");
    let config = config_text(&app);
    assert!(config.contains("enabled = true"), "{config}");
    assert!(config.contains("task = \"alt-d\""), "{config}");
    assert!(config.contains("search = \"s\""), "{config}");

    // Both new keys work at once.
    app.key("s");
    app.see(" Search ");
    app.key("Escape");
    app.gone(" Search ");
    app.key("Enter");
    app.see(" EDIT ");
    app.key("Alt+d");
    app.see("TODO sit quietly for five breaths");

    app.finish(
        GRAPH,
        &today(),
        "- TODO sit quietly for five breaths",
        &["TODO sit quietly for five breaths"],
    );
}

/// *Config file*: the same settings written by hand, comments kept, and a
/// file with a mistake.
#[test]
fn config_file() {
    let mut app = App::new("config_file");
    std::fs::create_dir_all(app.config_file().parent().unwrap()).unwrap();
    std::fs::write(
        app.config_file(),
        "# calm evenings\n[tasks]\nenabled = false   # no lists for now\n\n\
         [keys]\ntask = \"alt-d\"\n",
    )
    .unwrap();
    app.start();
    create_database(&app);
    // The file is in effect: no Tasks box.
    app.gone(" Tasks ");
    app.type_text("rest came easily tonight");
    app.see("rest came easily tonight");

    // A change on the options screen keeps the comments and the layout.
    app.key("Escape");
    app.see(" NAV ");
    option(&app, 8, "Task tracking");
    app.see("Task tracking            no");
    app.key("Enter");
    app.see("Task tracking            yes");
    close_options(&app);
    app.see(" Tasks ");
    assert_eq!(
        config_text(&app),
        "# calm evenings\n[tasks]\nenabled = true   # no lists for now\n\n\
         [keys]\ntask = \"alt-d\"\n"
    );
    // The key of the file is the task key.
    app.key("Enter");
    app.see(" EDIT ");
    app.key("Alt+d");
    app.see("TODO rest came easily tonight");
    app.quit();

    // A mistake in the file: defaults are used and a warning is shown.
    let broken = "[tasks]\nenabled = false\n\n[layout]\neditor_width_percent = 5\n";
    std::fs::write(app.config_file(), broken).unwrap();
    app.start();
    app.see("Open database");
    app.see("config.toml ignored");
    app.unlock();
    app.see("config.toml ignored");
    app.see(" Tasks ");
    // A change to another setting is not written to a file with a mistake.
    app.key("Escape");
    app.see(" NAV ");
    option(&app, 8, "Task tracking");
    app.key("Enter");
    app.see("config.toml has a mistake");
    close_options(&app);
    assert_eq!(config_text(&app), broken);
    // A change that corrects the mistake is written, and only that value.
    option(&app, 4, "Page width");
    app.key("Right");
    app.see("Page width               67 %");
    close_options(&app);
    assert_eq!(config_text(&app), broken.replace("= 5", "= 67"));

    app.finish(
        GRAPH,
        &today(),
        "- TODO rest came easily tonight",
        &["TODO rest came easily tonight"],
    );
}

/// *Cmd+Z on a Mac*: `log-vault --keys` prints the keys that arrive and opens
/// no database.
#[test]
fn cmd_z_on_a_mac() {
    let mut app = App::new("cmd_z_on_a_mac");
    app.start_with(&["--keys"]);
    app.see("Press keys to see what arrives. q quits.");
    app.key("Ctrl+Z");
    app.see("+ Char('z')");
    app.see("Ctrl-Z");
    app.key("Enter");
    app.see("+ Enter");
    app.key("q");
    assert_eq!(app.wait_exit(), Some(0), "{}", app.screen());
    app.terminal_is_given_back();
    // No database: none at the default place either.
    assert!(!app.dir().join("data").exists());
    assert!(!app.database().exists());
}

/// The rows of the table met before there is an editor, and bad arguments.
/// No database is left behind.
fn refused_before_the_editor(app: &mut App) {
    // Bad command-line arguments: the usage text and exit code 2.
    app.start_with(&["--sunrise"]);
    assert_eq!(app.wait_exit(), Some(2), "{}", app.screen());
    app.see("Usage: log-vault [--import <file.edn>] [<database>]");
    app.terminal_is_given_back();

    // A file that can't be read: said before a password is asked for.
    let database = app.database().to_string_lossy().into_owned();
    app.start_with(&["--import", "missing.edn", &database]);
    assert_eq!(app.wait_exit(), Some(1), "{}", app.screen());
    app.see("Can't read missing.edn: no such file");
    app.terminal_is_given_back();

    // Not EDN, and EDN that is not a Logseq export. No database is created.
    for (text, message) in [
        ("{:breath \"slow\"", "Not EDN: line"),
        ("{:breath \"slow\"}", "Not a Logseq EDN export"),
    ] {
        std::fs::write(app.dir().join("notes.edn"), text).unwrap();
        app.start_with(&["--import", "notes.edn", &database]);
        app.see("Create database");
        for field in [PASSWORD, PASSWORD] {
            app.type_text(field);
            app.key("Enter");
        }
        // The graph field holds the file's name already.
        app.key("Enter");
        app.see(message);
        app.quit();
        assert!(!app.database().exists(), "a database was created");
    }

    // `log-vault <path>` in a folder that doesn't exist.
    let nowhere = app.dir().join("no-such-folder/journal.db");
    app.start_with(&[&nowhere.to_string_lossy()]);
    app.see("Create database");
    for field in [PASSWORD, PASSWORD, GRAPH] {
        app.type_text(field);
        app.key("Enter");
    }
    app.see("That folder doesn't exist");
    app.quit();
    assert!(!nowhere.exists());
}

/// *If something goes wrong*: the messages of the table, and bad arguments.
#[test]
fn if_something_goes_wrong() {
    let mut app = App::new("if_something_goes_wrong");

    refused_before_the_editor(&mut app);

    app.start();
    create_database(&app);

    // Ctrl-B on a block with no text.
    app.key("Ctrl+B");
    app.see("An empty block can't be opened");
    app.type_text("evening calm with #balance");
    app.see("evening calm with #balance");
    // Esc closes the list of names, if it is open.
    app.see("+ New page");
    app.key("Escape");
    app.gone("+ New page");

    // A page name that can't be a link, and an empty one.
    app.key("Ctrl+]");
    app.see("Open link");
    app.key("Enter");
    app.gone("Open link");
    app.see("Linked");
    app.key("Escape");
    app.see(" NAV ");
    app.key("r");
    app.see("Rename");
    app.keys("Backspace", "balance".len());
    app.type_text("a]");
    app.key("Enter");
    app.see("Names can't hold [[ or ]], or start with [ or end with ]");
    app.keys("Backspace", 2);
    app.key("Enter");
    app.see("Enter a name");
    app.key("Escape");
    app.gone("Enter a name");

    // A graph name left empty.
    app.key("g");
    app.see("+ New graph");
    app.key("Down");
    app.key("Enter");
    app.key("Enter");
    app.see("Enter a name");
    app.keys("Escape", 2);
    app.gone("+ New graph");

    // A task state keeps its name. The graphs list leaves to the journals:
    // → → into the pages, ↑ into the Tasks box.
    app.keys("Right", 2);
    app.key("Up");
    app.see("▶ DONE");
    app.key("r");
    app.see("Rename page");
    app.type_text(" later");
    app.key("Enter");
    app.see("A task state can't be renamed");
    app.key("Escape");
    app.gone("Rename page");

    // The task key while task tracking is off. Back to today's journal first.
    app.quit();
    app.start();
    app.unlock();
    app.key("Escape");
    app.see(" NAV ");
    option(&app, 8, "Task tracking");
    app.key("Enter");
    app.see("Task tracking            no");
    close_options(&app);
    app.key("Enter");
    app.see(" EDIT ");
    app.key("Ctrl+T");
    app.see("Task tracking is off");
    app.quit();

    // A wrong password.
    app.start();
    app.see("Open database");
    app.type_text("not the password");
    app.key("Enter");
    app.see("Wrong password, or not a log-vault database");

    // Another log-vault, such as the Mac app, has the database open.
    let other = lv_store::InUse::take(&app.database()).unwrap();
    app.type_text(PASSWORD);
    app.key("Enter");
    app.see("This database is already open in another log-vault");
    drop(other);
    app.unlock();
    app.see("evening calm with #balance");

    app.finish(
        GRAPH,
        &today(),
        "- evening calm with #balance",
        &["evening calm with #balance"],
    );
}

/// A row of the options screen: the setting and the value it shows.
fn row(name: &str, value: &str) -> String {
    format!("{name:<25}{value}")
}

/// *Options*: `←` and `Space` change a setting, a colour and wrapping show at
/// once, and the config file gets the new values.
#[test]
fn options_change_the_look() {
    let app = App::create("options_change_the_look");
    let long = "the morning practice began with Mountain pose and a slow count of \
                breaths, then Tree pose for a while, and it ended in a long quiet \
                rest beside the open window";
    app.type_text(long);
    app.key("Enter");
    app.type_text("calm after");
    app.see("calm after");
    // A long block continues on the next row.
    app.see("window");
    app.key("Escape");
    app.see(" NAV ");
    let border = app.cell_of("┌ Tasks ").fg;

    // A colour: ← steps back, Space steps on again.
    option(&app, 6, "Border colour");
    app.see(&row("Border colour", "darkgray"));
    app.key("Left");
    app.see(&row("Border colour", "gray"));
    close_options(&app);
    assert_ne!(app.cell_of("┌ Tasks ").fg, border);
    assert!(config_text(&app).contains("border = \"gray\""));
    option(&app, 6, "Border colour");
    app.key("Space");
    app.see(&row("Border colour", "darkgray"));
    close_options(&app);
    assert_eq!(app.cell_of("┌ Tasks ").fg, border);
    option(&app, 6, "Border colour");
    app.key("Left");
    app.see(&row("Border colour", "gray"));

    // ← on a number.
    app.key("Up");
    app.see("▸ Accent colour");
    app.key("Up");
    app.see("▸ Page width");
    app.key("Left");
    app.see(&row("Page width", "65 %"));
    close_options(&app);

    // Wrapping off: the long block is cut with `…`.
    option(&app, 0, "Wrap blocks");
    app.see(&row("Wrap blocks", "yes"));
    app.key("Space");
    app.see(&row("Wrap blocks", "no"));
    close_options(&app);
    app.see("…");
    app.gone("window");

    let config = config_text(&app);
    for value in [
        "border = \"gray\"",
        "editor_width_percent = 65",
        "blocks = false",
    ] {
        assert!(config.contains(value), "{config}");
    }

    app.finish(
        GRAPH,
        &today(),
        &format!("- {long}\n- calm after"),
        &["the morning practice", "…", "calm after"],
    );
}

/// *Options*: wrapping of the block being typed in, of titles and of the pages
/// list, and the accent and error colours. All show at once and are still set
/// after a new start. A colour written by hand is left alone.
#[test]
fn options_wrap_and_colours() {
    let long = "slow breathing in Mountain pose, then a long and quiet rest on \
                the mat beside the open window";
    let page = "Evening practice with slow breathing, Tree pose and a long rest \
                near the open garden gate";
    let pages = [
        (today(), format!("- {long}")),
        (page.to_string(), "- felt steady".to_string()),
    ];
    let mut app = App::with_pages("options_wrap_and_colours", &pages);
    app.start();
    app.unlock();

    // The block being typed in is on two rows. Without wrapping it is on one,
    // which scrolls sideways to the cursor.
    app.key("Up");
    app.key("End");
    app.see("slow breathing in");
    app.see("open window");
    app.key("Escape");
    app.see(" NAV ");
    option(&app, 1, "Wrap the focused block");
    app.key("Enter");
    app.see(&row("Wrap the focused block", "no"));
    close_options(&app);
    app.key("Enter");
    app.see(" EDIT ");
    app.key("End");
    app.gone("slow breathing in");
    app.see("open window");

    // A long name is cut in the title and in the pages list.
    app.click("Evening practice");
    app.see("felt steady");
    app.gone("garden gate");
    app.key("Escape");
    app.see(" NAV ");
    option(&app, 2, "Wrap titles");
    app.key("Enter");
    app.see(&row("Wrap titles", "yes"));
    close_options(&app);
    app.see_times("gate", 1);
    option(&app, 3, "Wrap the pages list");
    app.key("Enter");
    app.see(&row("Wrap the pages list", "yes"));
    close_options(&app);
    app.see_times("gate", 2);

    // The accent colour: the mode in the bottom bar has it.
    let mode = |app: &App| {
        let (x, y) = app.find(" NAV ");
        app.cell(x + 1, y).fg
    };
    let before = mode(&app);
    option(&app, 5, "Accent colour");
    app.see(&row("Accent colour", "cyan"));
    app.key("Left");
    app.see(&row("Accent colour", "magenta"));
    close_options(&app);
    assert_ne!(mode(&app), before);

    // The error colour: a message has it.
    option(&app, 8, "Task tracking");
    app.key("Enter");
    app.see(&row("Task tracking", "no"));
    close_options(&app);
    let message = "Task tracking is off";
    app.key("Enter");
    app.see(" EDIT ");
    app.key("Ctrl+T");
    let before = app.cell_of(message).fg;
    app.key("Escape");
    app.see(" NAV ");
    option(&app, 7, "Error colour");
    app.see(&row("Error colour", "red"));
    app.key("Right");
    app.see(&row("Error colour", "green"));
    close_options(&app);
    app.key("Enter");
    app.see(" EDIT ");
    app.key("Ctrl+T");
    assert_ne!(app.cell_of(message).fg, before);

    // A new start: everything is as it was set. The accent colour is now one
    // written by hand, which the screen doesn't change.
    app.quit();
    let config = config_text(&app).replace("\"magenta\"", "\"#ff8800\"");
    assert!(config.contains("\"#ff8800\""), "{config}");
    std::fs::write(app.config_file(), &config).unwrap();
    app.start();
    app.unlock();
    app.key("Escape");
    app.see(" NAV ");
    option(&app, 5, "Accent colour");
    for (name, value) in [
        ("Wrap the focused block", "no"),
        ("Wrap titles", "yes"),
        ("Wrap the pages list", "yes"),
        ("Accent colour", "#FF8800"),
        ("Error colour", "green"),
        ("Task tracking", "no"),
    ] {
        app.see(&row(name, value));
    }
    app.key("Right");
    app.see("A custom colour is changed in");
    app.see(&row("Accent colour", "#FF8800"));
    close_options(&app);
    assert_eq!(config_text(&app), config);

    app.finish(GRAPH, page, "- felt steady", &["open window"]);
}

/// *Options*: a new key for every action of `[keys]` that `options` leaves
/// out. The new key works, and the old one does nothing.
#[test]
fn options_keys() {
    let app = App::create("options_keys");
    app.key("Escape");
    app.see(" NAV ");
    option(&app, 10, "Undo key");
    for (name, letter) in [
        ("Undo key", "u"),
        ("Redo key", "r"),
        ("Copy key", "c"),
        ("Cut key", "x"),
        ("Paste key", "v"),
        ("Task key", ""),
        ("Open link key", "l"),
        ("Open block key", "b"),
        ("Back key", "o"),
    ] {
        app.see(&format!("▸ {name}"));
        if !letter.is_empty() {
            app.key("Enter");
            app.see("press a key…");
            app.key(&format!("Alt+{letter}"));
            app.see(&row(name, &format!("Alt-{}", letter.to_uppercase())));
        }
        app.key("Down");
    }
    close_options(&app);
    app.key("Enter");
    app.see(" EDIT ");

    // After each old key a letter is typed: it stands where it would if the
    // old key had not been pressed.
    app.type_text("calm");
    app.key("Ctrl+Z");
    app.type_text("1");
    app.see("- calm1");
    app.key("Alt+u");
    app.gone("calm");
    app.key("Ctrl+R");
    app.key("Alt+r");
    app.see("- calm1");

    // Copy and paste: the old copy key leaves nothing to paste.
    app.keys("Shift+Left", 5);
    app.key("Ctrl+C");
    app.key("End");
    app.key("Alt+v");
    app.type_text("2");
    app.see("- calm12");
    app.keys("Shift+Left", 6);
    app.key("Alt+c");
    app.key("End");
    app.key("Ctrl+Y");
    app.type_text(" ");
    app.key("Alt+v");
    app.see("- calm12 calm12");
    // Cut.
    app.keys("Shift+Left", 6);
    app.key("Ctrl+X");
    app.key("End");
    app.type_text("3");
    app.see("- calm12 calm123");
    app.keys("Shift+Left", 7);
    app.key("Alt+x");
    app.type_text("rest");
    app.see("- calm12 rest");
    app.gone("calm123");

    // Open the block alone, and go back.
    app.key("Enter");
    app.type_text("[[Tree pose]] today");
    app.see("[[Tree pose]] today");
    app.key("Ctrl+B");
    app.type_text(" 4");
    app.see("today 4");
    app.see("- calm12 rest");
    app.key("Alt+b");
    app.gone("- calm12 rest");
    app.key("Alt+o");
    app.see("- calm12 rest");

    // Open a link, and go back.
    app.key("End");
    app.key("Ctrl+]");
    app.type_text("5");
    app.see("today 45");
    app.key("Alt+l");
    app.see("Open link");
    app.key("Enter");
    app.see("┌ Tree pose");
    app.key("Ctrl+O");
    app.type_text("steady");
    app.see("- steady");
    app.see("┌ Tree pose");
    app.key("Alt+o");
    app.gone("┌ Tree pose");
    app.see("- calm12 rest");

    let config = config_text(&app);
    for value in [
        "undo = \"alt-u\"",
        "redo = \"alt-r\"",
        "copy = \"alt-c\"",
        "cut = \"alt-x\"",
        "paste = \"alt-v\"",
        "open_link = \"alt-l\"",
        "open_block = \"alt-b\"",
        "back = \"alt-o\"",
    ] {
        assert!(config.contains(value), "{config}");
    }
    app.finish(
        GRAPH,
        &today(),
        "- calm12 rest\n- [[Tree pose]] today 45",
        &["- calm12 rest"],
    );
}

/// *Options* and *Config file*: every action needs its own key, and with Ctrl
/// a letter that does something else can't be used.
#[test]
fn keys_that_are_refused() {
    let mut app = App::new("keys_that_are_refused");
    std::fs::create_dir_all(app.config_file().parent().unwrap()).unwrap();
    app.start();
    create_database(&app);

    // On the options screen: the redo key keeps its old value.
    app.key("Escape");
    app.see(" NAV ");
    option(&app, 11, "Redo key");
    for key in ["Ctrl+Z", "Ctrl+K"] {
        app.key("Enter");
        app.see("press a key…");
        app.key(key);
        app.gone("press a key…");
        app.see(&row("Redo key", "Ctrl-R"));
    }
    close_options(&app);
    assert_eq!(config_text(&app), "");
    app.quit();

    // In the file: it is ignored, with a warning of one line. The defaults
    // are used, so the Tasks box is there.
    for keys in ["undo = \"ctrl-u\"\nredo = \"ctrl-u\"", "task = \"ctrl-k\""] {
        let text = format!("[tasks]\nenabled = false\n\n[keys]\n{keys}\n");
        std::fs::write(app.config_file(), &text).unwrap();
        app.start();
        app.see("config.toml ignored");
        app.unlock();
        app.see("config.toml ignored");
        app.see(" Tasks ");
        let screen = app.screen();
        let warnings = screen.matches("config.toml ignored").count();
        assert_eq!(warnings, 1, "{screen}");
        app.key("Escape");
        app.see(" NAV ");
        option(&app, 10, "Undo key");
        app.see(&row("Undo key", "Ctrl-Z"));
        app.see(&row("Task key", "Ctrl-T"));
        close_options(&app);
        app.quit();
        assert_eq!(config_text(&app), text);
    }
    app.start();
    app.unlock();
    app.type_text("rest and breathe");
    app.see("rest and breathe");

    app.finish(
        GRAPH,
        &today(),
        "- rest and breathe",
        &["rest and breathe", "config.toml ignored"],
    );
}

/// *If something goes wrong*: the export of a database-based Logseq graph is
/// refused, and no database is made.
#[test]
fn a_logseq_database_export_is_refused() {
    let mut app = App::new("a_logseq_database_export_is_refused");
    let export = app.dir().join("yoga.edn");
    // Made up, in the shape of such an export.
    std::fs::write(
        &export,
        "{:pages-and-blocks\n [{:page {:block/title \"Breath\"}\n   \
         :blocks [{:block/title \"slow and calm\"}]}]}",
    )
    .unwrap();
    app.start_import(&export);
    app.see("Create database");
    for field in [PASSWORD, PASSWORD] {
        app.type_text(field);
        app.key("Enter");
    }
    // The graph field holds the file's name already.
    app.key("Enter");
    app.see("This is a Logseq DB-graph export");
    app.quit();
    assert!(!app.database().exists(), "a database was created");
}
