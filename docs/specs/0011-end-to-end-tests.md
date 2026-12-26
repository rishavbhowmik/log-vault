# 0011 — End-to-end tests and the README

Status: built. What came out differently and what the tests found: section 12. The faults that are still open are in spec 0012.

Contents: 1 Goal · 2 What is not tested today · 3 Words · 4 Decisions · 5 The story · 6 New crate · 7 Build order · 8 Tests · 9 Docs and rule map · 10 Not in this spec · 11 Your answers · 12 Built and found

---

## 1. Goal
Before the first release:

- The real program is tested, feature by feature as `docs/manual.md` describes it. Mainly what it does to the data, not only what the screen shows.
- The README shows the main points with animated examples, recorded from those tests.

Main flows only. Edge cases are not in this spec.

---

## 2. What is not tested today
The flow tests (`crates/log-vault/tests/flows.rs`) call the app's logic directly. The real program never runs in a test. So nothing tests:

- `main.rs`: the arguments, the three threads, the tick, giving the terminal back;
- what a real terminal sends for a key or a click: `Ctrl-]`, `Shift+Enter`, right click, a paste;
- the real `open` command for web links;
- what is in the database file after a quit, or after the program is killed.

---

## 3. Words
| Word | Meaning |
|---|---|
| **End-to-end test** | A test that starts the built program in a terminal session without a window, sends keys and mouse, and reads the screen. |
| **Scenario** | One end-to-end test for one heading of the manual. |
| **Closing check** | The checks every scenario ends with (decision 4). |
| **Operations test** | An end-to-end test of what happens to the data when the program is killed, resized or flooded. |

---

## 4. Decisions

### End-to-end tests
1. The tests are written in Rust with `tui-test-rs` (section 6), in a new crate `e2e-tests`. They run with `cargo test --manifest-path e2e-tests/Cargo.toml`. `cargo test` does not run them.
2. At least one scenario for each heading of `docs/manual.md`. It follows the steps the manual gives, as a user would. Section 5 lists them.
3. A test reads the headings of `docs/manual.md` and fails if one has no scenario.
4. Every scenario ends with the closing check:
    - `Ctrl-Q` ends the program with exit code 0, and the terminal is given back;
    - the database opens with `lv-store` and the password, the integrity check passes, and the stored blocks are what the scenario wrote;
    - the program is started again and shows the same page as before;
    - a marker text typed in the scenario is in no file of the temp folder as plain text.
5. A scenario waits for a text on the screen. It never sleeps.
6. **The manual and the tests don't differ.** A scenario checks the intended behaviour, which is what the manual says. Where the program doesn't do that yet, the scenario is not bent: it is marked `#[ignore = "…"]` with the fault in words. The suite stays green, `-- --ignored` runs these, and the mark goes when the program is fixed.

### Operations tests
7. Killed (`KILL`) while typing: the database opens again, the integrity check passes, and everything saved before is there.
8. Killed during a large import, while the pages are being written: the same, and the import is there whole or not at all. `Ctrl-Q` at that moment gives the terminal back at once.
9. `TERM`, and a closed terminal: the same as 7.
10. A resize while a block is edited, down to tiny and back: no crash, and the text is kept.
11. A large paste arrives whole and is one undo step.

### Report
12. A failed test can be reviewed by watching it. `e2e-tests/report/report.md` shows, for each failed test, the message, the line of the step, the manual heading and a GIF of what the program did.
13. The tests write the report themselves. No agent, no extra command: a plain `cargo test` is enough.
14. The folder is gitignored. A test that passes again removes its GIF.
15. AI agents leave the GIFs alone unless the developer asks: a rule in `CLAUDE.md`, a line in the report, and `.claude/settings.json`, with which Claude Code asks before it opens a GIF. The report has everything as text too.
16. `CONTRIBUTING.md` explains this process to people who start on the project. (The usual name: GitHub shows it to them.)

### Safety
17. In every test a new temp folder is `HOME`, `XDG_CONFIG_HOME` and `XDG_DATA_HOME`, and the database path is given as an argument. The real database and config can't be reached.
18. `PATH` starts with a folder that holds a fake `open` and `xdg-open`. They only write their argument to a file. No browser opens, and the test reads which address was asked for.
19. All text in tests and recordings is made up.

### Sample text
20. Every scenario is part of one story: someone keeps a yoga journal (section 5). The text is written for the tests. The article in section 11 is only where the ideas of what such a journal holds come from: a short entry after each class, breath, energy, one thing learned, one thing for next time, rereading to find patterns.
21. The text is plain and respectful: practice, breath, balance, calm. No body parts. The poses named are *Tree pose* and *Mountain pose*.

### README
22. First line: "A journal for the terminal, inspired by Logseq. Everything is in one SQLite file, encrypted with SQLCipher (AES-256) and your password." SQLite and the encryption are named there and nowhere else. No cipher settings, and no list of what Logseq has.
23. Four parts, each with one GIF and two or three lines, in this order:
    - **A page for every day:** the journal by date, in blocks;
    - **Links, which a paper diary can't do:** pages and topics, and what collects on them;
    - **Search while you type:** with the measured time;
    - **Private:** Logseq gave ownership of the files, log-vault adds privacy.
24. After them: how to run it, the import from Logseq, and links to the lasting docs. Nothing else from the manual. No link to `docs/specs/`.
25. A number is measured on the release build, and section 12 says how.
26. The GIFs are four scenarios of their own, `tests/readme.rs`, run with recording on and slower typing: `LV_RECORD=1 cargo test --manifest-path e2e-tests/Cargo.toml --test readme -- --test-threads=1` writes them to `docs/demo/`. The normal run plays the same scenarios without recording.
27. A journal page in a GIF shows the day of the recording. Nothing in the app changes for it.

---

## 5. The story

| The story | Manual heading |
|---|---|
| First evening: choose a password, the journal opens on today | Start |
| After class: `45 min morning practice`, with nested blocks for breath, energy, learned | Writing |
| "Next time: hold the balance longer" becomes a `TODO`, later `DOING`, `DONE` | Tasks |
| Typing `[[Tree pose]]`, `#breath`, `#balance`: names are offered | Suggestions while typing a link |
| "Same wobble as last Thursday": a reference to that block with `((`; the teacher's video as a web link; the box *Open link* | Links to pages and blocks |
| Opening *Tree pose*: every day that named it is there, and is edited in place | Linked references |
| One block of a long entry opened alone | Block view |
| `Poses/Tree` and `Poses/Mountain` under `Poses` | Hierarchy |
| Back through the days of the week, the side lists, the way back | Moving around |
| Monthly reread: `f`, "balance", across a year of entries | Search |
| A second graph, *Teaching notes* | Graphs list |
| `Tree` renamed to `Tree pose`, merged with the page that exists | Rename and merge |
| The last mention of a pose is deleted, and its page goes | When pages disappear |
| Click, right click, wheel | Mouse |
| Task tracking off and on, a changed key | Options, Config file |
| Two years of notes come over from Logseq | Import from Logseq |
| Wrong password, bad arguments, a file that can't be read | If something goes wrong |
| What the terminal sends for a key (`--keys`) | Cmd+Z on a Mac |

The year of entries for the search scenario is made by the test from a fixed list of sentences.

---

## 6. New crate: `tui-test-rs`

- **What for:** to run the real program in a terminal session, send keys and mouse, read the screen, and record GIFs.
- **Version:** 0.1.2 (2026-12-14), with its features for GIF recording and one font.
- **What it can do,** from its README, release notes and docs (read 2026-12-26, not used yet): text, named keys with `Ctrl`, `Alt`, `Shift`, raw bytes, a click with the left or right button, the wheel, a resize; the screen text, cells with colour and style, the cursor, waiting for a text, the exit code, terminal modes, `TERM` and `KILL`; GIF, APNG and asciicast. It runs inside the test; no daemon.
- **Where:** only `e2e-tests`, which is not published and is a workspace of its own with its own `Cargo.lock`. The app's `Cargo.lock` does not change.
- **Side effect:** it needs Rust 1.90. Only `lv-e2e` asks for that; the workspace stays at 1.89.
- **Risks:** below 1.0, and three weeks old in this form, so its API may change. Its docs say nothing about telemetry or network use. Step 2 reads its source for that, and counts the crates it brings.
- **Why not Python:** `tui-test` has a Python library too. In Rust there is one toolchain, and the test can open the database with `lv-store`.

---

## 7. Build order
After each step all checks pass and I stop, so you can review.

| Step | What | Written by |
|---|---|---|
| **1. README text** | Decisions 22 to 24, with marked places for the GIFs and numbers. Built. | me |
| **2. Trial** | In the temp folder, nothing in the repo: `tui-test-rs` builds, runs log-vault, sends a right click, `Ctrl-]`, `Shift+Enter` and a paste, and writes one GIF. If a key can't be sent, another way is proposed before step 3. | me |
| **3. Harness** | `e2e-tests`: `tests/support/mod.rs` (start, keys, wait for a text, quit, closing check), and the scenarios *Start* and *Writing* as the pattern. | me |
| **4. Scenarios** | The other headings of section 5. | Sonnet subagents |
| **5. Operations tests** | Decisions 7 to 11, `tests/operations.rs`. | me |
| **6. GIFs and numbers** | Decisions 25 to 27. The README is filled in. | me |
| **7. Review** | Every scenario against the manual, decision 6, the report (12 to 16). | me; missing scenarios: Sonnet subagents |

**Step 4:**
- One subagent for each group of headings, each in its own file: `tests/links.rs`, `tests/tasks.rs`, `tests/moving.rs`, `tests/graphs_import.rs`, `tests/options_errors.rs`.
- Each gets its sections of the manual, its rows of section 5, the harness, the two pattern scenarios, and decisions 2, 4, 5 and 17 to 21.
- A subagent uses only the harness. What it needs added, it reports.
- Where the manual and the program disagree, a subagent changes neither and reports it.
- A subagent runs its file until it passes three times in a row.
- I read every scenario against the manual and run the whole suite.

**What the tests find:** each bug gets a failing test and a line in section 12. An obvious slip is fixed and reported. Where the right behaviour is a choice, I stop and ask.

---

## 8. Tests
The work of this spec is tests. Its own checks:

- `cargo fmt --check`, clippy, `cargo test` as before.
- The end-to-end tests three times in a row, to see that it is not flaky.
- Each GIF is looked at before it goes into the README.
- Not checked: a real terminal window with a real browser.

---

## 9. Docs and rule map
- `docs/architecture.md`: a short part on the three kinds of tests (rules, flows, end to end), and a rule map row for the closing check, the list of manual headings and the report. `MAX_COPIES` is not raised.
- `README.md`: decisions 22 to 27.
- `CONTRIBUTING.md`: decision 16.

---

## 10. Not in this spec
- Edge cases of each feature.
- Two programs on one database.
- Windows.
- Speed tests.
- The release itself.
- Step 4 of spec 0010.

---

## 11. Your answers
- **The task:** "making the tool more reliable. Not just in terms of UI, but mainly in terms of operations." And: "think about creative ways to test this tool. (right now don't worry much about edge cases, but at least the main flows, feature by feature in the manual)".
- **Language:** "I am not sure if you are better coder in python or rust. I don't care."
- **Why now:** "This is crutial step we perform in spec 0011. Because after this we will do some release."
- **GIFs:** "before we do relase, we also need to put some animated examples in the README.md." And: "The GIF in the end can be derived from those tests."
- **Sample text:** a yoga journal. For what one holds, see https://yogateket.com/blog/yoga-journal-how-to-start-with-one: "idea wise", as a start for the concepts. No sample data is taken from it.
- **One story:** "you also need to showcase all fetures meantioned in the manual. (explain it like a story line)".
- **README, how much:** "Don't bloat, keep people engaged in the README.md". "that does not means every item in manual needs to be on README.md - but at least the main one."
- **README, the four parts:** "how the block style date wise journal is useful"; "how the ablity to link topics & pages is so powerful. something hand writeen dairies can not do."; "how amazing & fast our search is"; "Then the security. While Logseq gave us automomy to maintin our own journals, we are also giving privacy in the world where personal computers aren't isolated. And the system overheads is almost nothing when compared to Logseq."
- **README, first line:** "just saying its inspired by logseq is more intutitive." And: "mentioning sqlite & encryption system we are using is crutial", but "that sqlite things has to be in the start only. If someone is really interested in knowing how SQL cipher works, they can literally check the code."
- **Order of work:** "First just write the skelleton of the README. the move your entire focus on writing good tests by reading the manual. Use sonnet subagents to make sure they write clean test flows."
- **What a test checks:** "the manual.md and tests must not differ. We are must test what the intended behaviour."
- **What this spec is for:** "keep 0011 focused on thest only." The open issues go to spec 0012.
- **The report:** "The developer can always visually review how a test failed in the GIF output. These outputs won't go to commit, but when tests fail, they should be visible for review. A test report in a gitignored folder in md format summerising with the gif. (without help of any agent)"
- **GIFs and AI:** "keep some gaurd rails, so that AI won't start reading those GIF files & burn tokens for no reason. (unless developer explictly asks for it)"
- **The guide:** "we should make a CONTRIBUTION.md too, those who want to get started with understanding of this process."
- **This spec:** the README text was written before the spec. "without specs how will you even remember things I told you". The first version of this spec opened with a section of quotes; its wording now follows the earlier specs.

---

## 12. Built and found

### Built differently
- **`lv-e2e` is a workspace of its own.** `tui-test-rs` needs `unicode-width` 0.2.2 or newer and ratatui 0.29 allows only 0.2.0, so one lock file can't hold both. The crate is in `e2e-tests` at the top of the repo, not in `crates/`, so the workspace does not pick it up; its package name is `lv-e2e`. Its build goes to `e2e-tests/target`, which `.gitignore` now names.
- **The harness is `e2e-tests/src/lib.rs`,** not `tests/support/mod.rs`: nine test files use it.
- **The README scenes are four scenarios of their own** (`tests/readme.rs`). The manual scenarios check many small steps; a scene shows one thing at reading speed. They are tests too, with the closing check.
- **Scenes that need many days start from a database written through `lv-store`** (`App::with_pages`), not typed day by day.
- **`TERM`:** the terminal crate delivers it to the program as a hangup. The test is the same.
- **Test files:** `start_writing`, `links`, `tasks_pages`, `moving_search_mouse`, `graphs_import`, `options_errors`, `operations`, `readme`, `manual` (decision 3), `report` (decisions 12 to 14).

### The trial (step 2)
- Right click, `Ctrl-]`, `Shift+Enter`, a paste, a kill and a GIF all worked on the first try.
- `tui-test-rs` brings about 130 crates, all in the lock file of `lv-e2e` only. Its source has no network code (`std::net`, `reqwest`, `ureq`: nothing found).
- Two faults of the crate, worked around in the harness: its wheel always reports the top left cell, so the harness writes the wheel report itself; a session remembers how its last program ended, so every start gets a new session.

### Found and fixed
1. **A crash on quit.** `Ctrl-Q` could end the program with a segmentation fault: 2 of 3 runs of the search scene (a year of entries), and now and then elsewhere. The process ended while the worker thread was still in a query, and the exit tore OpenSSL down under it. The saved text was not affected: the save is done before the quit. `main` now waits for the worker, after the terminal is given back. (My first fix waited before that: a quit during an import froze the screen until the import was done. Found in the review, now a test.)
2. **The message for a bad page name was cut off.** The rename box is 46 columns; `Names can't hold [[ or ]], or start with [ or end with ]` is longer. `ui.rs::popup` now makes the box as wide as its message.
3. **Manual, *Start*:** it asked for one `Enter` more than there is. The `Enter` after the graph name creates the database.
4. **Manual, *Import from Logseq*:** a file that can't be read ends the program with the message, before the password, also when a database exists. The manual said the database opens as it was; that holds only for a file that can't be converted.
5. **Manual, *When pages disappear*:** a page made and emptied in the same visit goes without a message. `docs/concepts.md` said so; the manual did not.
6. **A window made small and large again was left almost empty.** When the size was back to what it had been, only the cells that changed were drawn, on a terminal that had thrown the rest away. The resize test failed 8 of 8 times alone. `main.rs::run` now draws everything again after a resize. 6 of 6 afterwards.

7. **A config file with a mistake.** The manual and `docs/concepts.md` said the options screen never writes to it. The program does, when the change corrects the mistake. You decided: the program is right, the docs are corrected.

### Found in the review of the tests
- **Tests that stepped around a fault.** The wheel and keys pressed while a page loads: now tests of what the manual says, ignored until spec 0012.
- **Weak tests:** the import was killed before anything was written; three of the four sizes of the resize were perhaps never drawn; nothing looked for readable text after a kill; the silent removal of a page was not checked. All four are now checked.
- **Statements of the manual that no scenario followed:** the default database place, more of *Writing* (new lines, joins, select and copy, `PageUp`, full screen, where the cursor starts, undo across pages), which names are offered, more search results, refused names, a merge with pages under it, colours and wrapping, refused keys, a Logseq DB-graph export. Nine new scenarios, each agrees with the program.

### Not tested
`Couldn't save` (needs a full disk) · `Import failed` · the old-database message · `Can't open the browser` · whether a real terminal sends Cmd keys · a real terminal window and a real browser.

### The number in the README
**Under 40 ms** for a search on 55,000 blocks: from spec 0010, section 17, release build: 0.8 ms for a rare word, 22 to 36 ms for common ones.

### Checks
- `cargo fmt --check`, clippy and `cargo test` in the main workspace: pass. The rule map test passes; `MAX_COPIES` is still 47.
- `lv-e2e`: 44 tests pass, three runs in a row; 5 more are ignored and fail as they say. Fmt and clippy clean. The search scene, which used to crash on quit: 10 of 10.
- Recording for the report costs no time one can measure. A failed test takes a few seconds more, for its GIF.
- Each GIF: frames looked at.
