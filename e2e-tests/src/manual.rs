//! Which scenario follows which heading of the manual.

/// The headings of `docs/manual.md`, each with the test file and the
/// scenario that follows it. A heading may have several.
pub const SCENARIOS: &[(&str, &str, &str)] = &[
    ("Start", "start_writing", "start"),
    ("Start", "start_writing", "the_default_place"),
    ("Import from Logseq", "graphs_import", "import_from_logseq"),
    (
        "Import from Logseq",
        "graphs_import",
        "an_import_says_what_happened",
    ),
    (
        "Import from Logseq",
        "options_errors",
        "a_logseq_database_export_is_refused",
    ),
    (
        "Import from Logseq",
        "graphs_import",
        "an_import_brings_files",
    ),
    // What is where on the screen, and the one mode key.
    ("Editor", "moving_search_mouse", "moving_around_nav_mode"),
    ("Editor", "moving_search_mouse", "the_bottom_bar"),
    ("Writing (EDIT mode)", "start_writing", "writing"),
    ("Tasks", "tasks_pages", "tasks"),
    (
        "Suggestions while typing a link",
        "links",
        "suggestions_while_typing_a_link",
    ),
    (
        "Suggestions while typing a link",
        "links",
        "which_names_are_offered",
    ),
    (
        "Links to pages and blocks",
        "links",
        "links_to_pages_and_blocks",
    ),
    ("Linked references", "links", "linked_references"),
    ("Block view", "links", "block_view"),
    ("Hierarchy", "tasks_pages", "hierarchy"),
    (
        "Moving around (NAV mode)",
        "moving_search_mouse",
        "moving_around_nav_mode",
    ),
    ("Search", "moving_search_mouse", "search"),
    (
        "Search",
        "moving_search_mouse",
        "more_results_and_long_blocks",
    ),
    ("Graphs list", "graphs_import", "graphs_list"),
    ("Files list", "graphs_import", "files_list"),
    ("Rename and merge", "tasks_pages", "rename_and_merge"),
    ("Rename and merge", "tasks_pages", "names_that_are_refused"),
    (
        "Rename and merge",
        "tasks_pages",
        "merging_with_pages_under_it",
    ),
    (
        "When pages disappear",
        "tasks_pages",
        "when_pages_disappear",
    ),
    ("Mouse", "moving_search_mouse", "mouse"),
    (
        "Mouse",
        "moving_search_mouse",
        "the_wheel_scrolls_past_the_open_day",
    ),
    (
        "Mouse",
        "moving_search_mouse",
        "the_wheel_leaves_the_page_alone",
    ),
    (
        "Mouse",
        "moving_search_mouse",
        "every_step_of_the_wheel_counts",
    ),
    (
        "Moving around (NAV mode)",
        "moving_search_mouse",
        "every_arrow_moves_a_day",
    ),
    (
        "Writing (EDIT mode)",
        "moving_search_mouse",
        "nothing_typed_is_lost_on_the_way_back",
    ),
    ("Writing (EDIT mode)", "start_writing", "lines_and_joins"),
    (
        "Writing (EDIT mode)",
        "start_writing",
        "select_copy_cut_paste",
    ),
    (
        "Writing (EDIT mode)",
        "start_writing",
        "long_page_and_full_screen",
    ),
    (
        "Writing (EDIT mode)",
        "start_writing",
        "where_the_cursor_is_and_undo",
    ),
    (
        "Writing (EDIT mode)",
        "start_writing",
        "enter_goes_up_from_an_empty_block",
    ),
    (
        "Writing (EDIT mode)",
        "start_writing",
        "enter_in_an_empty_block_beside_others",
    ),
    (
        "Writing (EDIT mode)",
        "start_writing",
        "enter_goes_up_whatever_happens_around_it",
    ),
    (
        "Writing (EDIT mode)",
        "start_writing",
        "enter_goes_up_inside_a_box",
    ),
    ("Options", "options_errors", "options"),
    ("Options", "options_errors", "options_change_the_look"),
    ("Options", "options_errors", "options_wrap_and_colours"),
    ("Options", "options_errors", "options_keys"),
    ("Config file", "options_errors", "config_file"),
    ("Config file", "options_errors", "keys_that_are_refused"),
    ("Cmd+Z on a Mac", "options_errors", "cmd_z_on_a_mac"),
    (
        "If something goes wrong",
        "options_errors",
        "if_something_goes_wrong",
    ),
];
