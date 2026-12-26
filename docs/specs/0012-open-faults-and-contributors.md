# 0012 — Open faults, and a project that is easy to join

Status: section 2 is decided and built, see section 5. The documents were checked against the code, see section 6. Section 3 is still to be discussed.

Contents: 1 Goal · 2 Open faults · 3 Easy for future contributors · 4 Your answers · 5 Built · 6 The check of the documents

---

## 1. Goal
- The program does everything the manual says. The end-to-end tests of spec 0011 found where it doesn't.
- Someone new can start on the project without help.

---

## 2. Open faults
Each fault with a test has it in `e2e-tests/`, ignored. The fix is done when the `#[ignore]` is gone and the test passes. `cargo test --manifest-path e2e-tests/Cargo.toml -- --ignored` shows them all, with GIFs in `e2e-tests/report/report.md`.

### The wheel
The manual: "The wheel scrolls what is under the pointer."

1. **The journals list jumps back to the open day** when anything is read or saved. Test: `the_wheel_scrolls_past_the_open_day`.
2. **Scrolling the pages list moves the page back to its cursor.** Test: `the_wheel_leaves_the_page_alone`.
3. **Fast steps on the pages list are lost.** Test: `every_step_of_the_wheel_counts`.

The reason for 1 and 2: after every answer of the worker the editor scrolls the page and the journals so that the cursor and the open day are in view (`editor.rs::keep_cursor_visible`). For 3: each step starts from the last answer, not from the last step.

**My recommendation:** bring the cursor and the open day into view only when they moved, and count the wheel steps in the editor.

### Keys while a page loads
4. **A key pressed while a page loads is lost.** Two fast `↓` in the journals move one day; the first letters typed after `Ctrl-O` are missing. It is on purpose in the code (`loading`), but the manual doesn't say it, and typed text is lost. Tests: `every_arrow_moves_a_day`, `nothing_typed_is_lost_on_the_way_back`.

**My recommendation:** keep the keys and use them when the page is there.

### Other
5. **An end by a signal leaves the terminal as it was:** on the program's own screen, with the mouse taken. The data is safe. A handler needs a new crate (`signal-hook`) or `unsafe`. No test yet. **My recommendation:** add the crate.
6. **A status message takes the place of the graph's name.** The manual says the bottom row shows the graph you are in. **My recommendation:** keep the program and say it in the manual.
7. **`Can't open the browser`:** the manual says the system's command failed. The program says it only if the command can't be started, not if it ends with an error. **My recommendation:** correct the manual.
8. **A key pressed in the same instant as a resize comes late:** it shows only with the next key. The fault is in `crossterm` 0.28 (`event/source/unix/mio.rs`): it handles the resize and leaves the key waiting. Rare for a person. No test. **My recommendation:** nothing now; look again when ratatui moves to a newer `crossterm`.

---

## 3. Easy for future contributors
To be discussed. What is there now: `CONTRIBUTING.md`, the rule map, the report of the end-to-end tests.

What I noticed, for the discussion:
- The project has no license, on purpose: "I never intended to give any license to anybody." The `license` lines in the `Cargo.toml` files are removed. To discuss: on what terms someone may send a change.
- No tests run on a server when someone sends a change.
- `docs/specs/` has the reasons for many decisions, but `CLAUDE.md` says it is temporary.

---

## 4. Your answers
- **The task:** "I will address the issue items in specs 0012." And: "infact in 0012 we will also discuss how we can make this project easy for future contributors."
- **Faults 1 to 4:** "do what you recommended."
- **Fault 5, signals:** "No, leave it". It is a known limit, in the manual.
- **Fault 6, the bottom bar:** "The option modal itself is great way to quickly see the shortcuts, they is no need to show shortcuts all the time." Then: "I think no need to show message or spinner in bottom bar. make it addtional popup that shoes up above bottom bar. (even when it shows spinner - it will tell why its spinning) gitui shows `more [.]`, after which it's bottom bar expands to show other shortcuts too. we can do same." It "can also wrap upto 3 lines if its not fitting".
- **After seeing it:** "Bottom Layout is way cleaner, but confusing. I think, those shortcuts should be shown when someone presses `h`, [.] looks confusing. also pageUp pageDown terms looks confusing." And: "idea is to keep it less confusing for new users, yet not bloat & overfil the layout". So the key is `h`, no longer free for the search key, and the page keys are only in the manual.
- **Then:** "Some shortcuts can be shows (the ones that are obvious possible next step - like when someone is on journal "press enter to edit", when in journal list or page list - use arrow key) always show the f to search. Also use some clean paritions i the bottom nav".
- **Fault 7, web links:** "opening a link a browser itself can give up information. so when someone wants to open a weburl, they should have some choice. (copy link to clip board or open the link in default browser)". Chosen: two keys in the box of links.
- **Fault 8, a key at the instant of a resize:** "No problem."

---

## 5. Built

| Fault | Now |
|---|---|
| 1, 2 | The cursor and the open day come into view after a key press or an opened page, not after background work |
| 3 | The editor remembers where the wheel went, and counts from there |
| 4 | Keys and pasted text wait for the page. They are dropped if it doesn't open |
| 5 | Two sentences in the manual, *Writing* |
| 6 | The bar has the mode, the graph, the next steps, the search and `h shortcuts`, with lines between. `h` opens it. Messages and the spinner are in a box above it |
| 7 | `Enter` opens the browser, `c` copies the address. The manual says when `Can't open the browser` appears |

- **No new crate.** The address is copied with `pbcopy`, `wl-copy` or `xclip`.
- **The five tests are no longer ignored.** New end-to-end test: `the_bottom_bar`. Copying is part of `links_to_pages_and_blocks`. The tests use fake clipboard commands.
- **Overrides spec 0010,** section *Web links*: opening in the browser is no longer the only thing the box does with an address, and it is no longer the one way out. Copying is the second.
- **Also corrected:** a browser or a config file that failed while a page was opening ended the wait for that page. Such a message now changes nothing else.

My choices, not asked for:
- The spinner shows after 0.3 seconds, so it doesn't flash at each save.
- The box moves to the top of the screen when you type where it would be.
- In EDIT mode the bar shows `Esc then f search` and no `h`: both are letters there.

---

## 6. The check of the documents
**The task:** "make table of every item in our documents", "use subagents to verify each", then "make the documents more concise & up to date with corrent state of the code". "don't change any behaviour without my permission".

**What was done**
- Every statement of `manual.md`, `concepts.md` and `architecture.md` was listed and checked against the code, then checked a second time: 1,947 statements, none flatly false, 204 loose in a detail. Those were corrected.
- "We must not drop any real information. No need to shorten it further infact." And: "if something describe in manual, don't repeat it in concepts.md", because "people read in order manual -> concepts -> architecture". So what the manual says was taken out of `concepts.md`, with a pointer to the manual's heading. Nothing else was cut.
- The check tables were working material and are not kept in the repository.

**Faults the check found, and your answers**

| Fault | Your answer | Now |
|---|---|---|
| In NAV, `Ctrl-O` acts like `o` | "If ignoring when ctrl is pressed, requires extra code, then no need" | Not changed |
| A config warning replaced the import's message | "keep on e2e test of this" | Both are shown, the import's message first |
| A failed import into an existing database had no `Import failed:` | "Okay keep prefix in error message" | The database opens as it was, with that message |
| Pasting over a selection is two undo steps | "if yes & chaging this needs more code, then no need" | Not changed |
| The open bar dropped a last shortcut that fitted | "okay then fix fault 5" | Fixed |
| A config file that can't be read gave no warning | "Show the warning." | It does |
| The suggestion list was not drawn where it fitted on neither side | "There always got to be some space, if not below, then above." | It takes the larger side and shows fewer rows |
| An empty block could be opened on some ways | "if block doesn't exist in DB, then don't open it. (mention it in manual)" | The code already refused a block that is not stored. The manual says it |

- **New end-to-end test:** `an_import_says_what_happened`.
- **Also corrected,** under "you can make the code more correct if you want to… just don't bloat the code": a Cmd key that does nothing is no longer typed as its letter, and an empty `XDG_DATA_HOME` or `XDG_CONFIG_HOME` counts as not set.
- **Left as they are:** the other faults of the check, all rare. They were not decided.
