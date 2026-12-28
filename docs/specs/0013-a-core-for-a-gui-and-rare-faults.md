# 0013 — A core a GUI can use, and the rare faults

Status: partly built. Done: sections 3 and 4, faults 1 and 2, the tests of the option settings and two weak tests of section 7. Dropped: fault 9. The rest is still a list to decide from, and section 8 a proposal to discuss.

Contents: 1 Where this comes from · 2 Already decided · 3 Sentences still not exact · 4 Not said in the documents · 5 Code faults · 6 The rule map · 7 Tests · 8 A core a GUI can use

---

## 1. Where this comes from
- For spec 0012, every statement of `manual.md`, `concepts.md` and `architecture.md` was checked against the code, twice. The checkers also noted faults in the code, and behaviour the documents don't mention.
- The faults a user meets in normal use were decided and built in spec 0012, section 6. This spec keeps the rest, so the working tables could be deleted.
- Every entry was found by reading the code, not by running it, unless it says otherwise. The lines are those of the commit that closed spec 0012. Check an entry again before building on it.
- "Rec." is my recommendation. Nothing is done until you say so.

---

## 2. Already decided, for the record

| What | Your answer |
|---|---|
| In NAV, `o`, `u`, `g` and `r` also act with Ctrl or Alt held, so `Ctrl-O` opens the options (`app.rs:344`, `editor.rs:1721`) | "If ignoring when ctrl is pressed, requires extra code, then no need" |
| Pasting or typing over selected text is two undo steps (`editor.rs:1531`) | "if yes & chaging this needs more code, then no need" |
| A window about 20 columns wide | "20column experience is not concern for us" |

The documents say the first two now.

---

## 3. Sentences still not exact
**Done: all 13 are corrected.** Found after the documents were corrected the first time. In entry 3 only the documents changed: the program's own hint still says "letters".

| # | Where | It says | The code |
|---|---|---|---|
| 1 | manual, *Editor* | The message box is at the top when you type where it would be | It stays above the bar when it would cover the typed row in both places (`bar.rs:276`). The concepts say it right |
| 2 | manual, *Search* | Blocks with the words side by side come first | Blocks holding the query exactly as typed come first (`lv-store search.rs:242`) |
| 3 | manual, *Search* and *Links to pages and blocks* | 3 or more letters | The code counts characters. The program's own hint says "letters" too |
| 4 | manual, *Mouse* | A click on a link puts the cursor there | Not with *Left click asks to open* on (`editor.rs:1988`) |
| 5 | manual, *Links to pages and blocks* | The block list has the keys of the page list; no new block is started | With only the hint row shown, `Enter` starts a new block (`editor.rs:1186`) |
| 6 | manual, *Search* and *Editor*, against the concepts | "Only journals with text"; "days with nothing written are dim" | The concepts say "with no block" and "not stored". See faults 27 and 28 |
| 7 | manual, *If something goes wrong* | A failed save is tried again each time you pause | An emptied linked reference is saved only on leaving (`editor.rs:839`) |
| 8 | concepts, *References* | Writing and saving leave the space in `[[ abc]]` | The task key writes a state link again without it (`lv-core refs.rs:386`) |
| 9 | concepts, *Writing and reading* | In NAV the page keeps the cursor's row in view | With a row of the hierarchy list selected it follows that row (`editor.rs:2147`) |
| 10 | architecture, rule map, the row on names and case | A link keeps the case it was typed in | An import writes every link in the first spelling of the file. The concepts say it right |
| 11 | architecture, rule map, the closing check row | Every scenario with a database ends with it; nothing is readable | Most do. Only blocks of 8 bytes or more of one page are searched for |
| 12 | architecture, rule map, pages list row | "name order" | Key order, as the other rows say (`lv-store lib.rs:413`) |
| 13 | manual and concepts | (nothing) | The two decisions of section 2 can be said: Ctrl with a NAV letter acts like the letter; pasting over a selection is two undo steps |

---

## 4. Not said in the documents
What a user or a contributor could be surprised by. **Done: all 8 are in the documents.**

| # | What | Evidence | Where it belongs |
|---|---|---|---|
| 1 | In search, page names fill the list first. With 3 or more matching pages, a matching journal shows only after `↓ more pages` | `backend.rs:533` | manual, *Search* |
| 2 | An opened web address is given to `open` or `xdg-open` as an argument, so it is in the list of running programs for a moment. For copying this is avoided, and the concepts say so | `backend.rs:825` | concepts, *Web links* |
| 3 | "Our copies of the password are wiped": the database library gets the password in its `PRAGMA key` text, which the app can't wipe. That the library keeps a copy was not checked | `lv-store lib.rs:294` | concepts, *One encrypted file* |
| 4 | An import leaves out a page that has no name entry, and its message then ends `, N pages skipped (no name)` | `lv-import logseq.rs:42`, `backend.rs:655` | concepts, *What becomes what* |
| 5 | When the options screen corrects a mistake in `config.toml`, the file's other settings apply only from the next start | `app.rs:329` | manual, *Config file* |
| 6 | The messages `Database error: …`, `File error: …` and `That no longer exists` are not in the error table | `lv-store lib.rs:28` | manual, *If something goes wrong* |
| 7 | `Ctrl-K` with text selected ignores the selection and deletes from the cursor | `editor.rs:1411` | concepts, *Deleting* |
| 8 | A ```` ``` ```` line that is never closed makes the rest of the block code, so links after it are not links | `lv-core refs.rs:126` | concepts, *References* |

---

## 5. Code faults
Faults 1 and 2 are fixed, 9 is dropped, the others are open. A fix that changes what you see needs your yes.

### Worth a look
| # | Fault | Evidence | Rec. |
|---|---|---|---|
| 1 | **Indented lines nest wrongly when pasted.** The first block is always depth 0, so pasting `    - a` and `    - b` makes `b` a child of `a`. A user meets it when copying part of an indented list | `lv-core block.rs:27` | **Fixed** that way |
| 2 | **`a[[DONE]] b` and `a[[DONE]]b` become `ab`** when the task key takes DONE off. The comment and the concepts say two words never join | `lv-core task.rs:74` | **Fixed** for `a[[DONE]] b`, which gives `a b`. `a[[DONE]]b` still gives `ab`: the concepts say so, and there was never a space between the two |
| 3 | **An error while a page opens ends the wait.** Any error reply (a failed search or list read) makes the editor think the page didn't open: waiting keys are dropped, and text typed before the page arrives can be lost. Needs a database error at that moment | `editor.rs:2348`, `app.rs:229` | Fix: only the reply to the page open ends the wait |
| 4 | **Quitting when something fails.** Every error is shown as `Couldn't save: … Ctrl-Q again quits without saving`, also when it was not a save. A second error replaces that message with one that doesn't offer the way out. A linked reference whose block is gone holds the first `Ctrl-Q` back with `That no longer exists`. After a failed quit an emptied box can stay over a deleted block | `app.rs:396`, `app.rs:426` | Look at the quit path as a whole, once |
| 5 | **The parent of `a]/b` is `a]`,** which is not an allowed name, but `u`, a click on the title or the hierarchy list open it, and text written there is saved. A debug build stops on it; a release build keeps a page no link can name | `editor.rs:1722`, `lv-store write.rs:44` | Fix: refuse to open a name that is not allowed |
| 6 | **A rename field for a name longer than 512 bytes opens empty** | `input.rs:23` | Open. Not by cutting the text, as I first said: `Enter` would then rename the page to the cut name |
| 7 | **A database made by a newer log-vault is called "older"** and you are told to create a new one. Can't happen until a later schema number exists | `lv-store lib.rs:285` | Fix the text when the number next changes |
| 8 | **A journal format can be outvoted on import.** Names already written `YYYY-MM-DD` vote too. If a file has more of them than real journal names (`Dec 6th, 2026`), the real journals stay normal pages | `lv-import logseq.rs:118`, `dates.rs:203` | Your call; may be intended |
| 9 | **Heat counts links from all graphs.** A block of an export imported twice has the links of both copies | `lv-store search.rs`, the heat query | **Dropped, not a fault.** The concepts say it, and the code says why: looking up the graph of each link would take most of the time |

### Text and blocks, rare input
| # | Fault | Evidence |
|---|---|---|
| 10 | A block whose first line is `- x` (pasted as `- - x`, or imported) keeps that text; a lone `-` on a first line stays. The concepts say a line starting with `- ` can't be inside a block | `lv-core block.rs:96` |
| 11 | A last block that ends with a line that is only `-` is stored with an empty block after it | `outline.rs:64` |
| 12 | A typed `- ` on a later line makes the next sibling; the same line left in the text until the save, or imported, makes a child | `outline.rs:259`, `lv-core block.rs:86` |
| 13 | A typed `- ` counts after any white space; the stored form and paste accept only spaces and tabs. The rule map lists this copy as debt | `editor.rs:1513` |
| 14 | The task key and the link reader don't agree on what "starts with a code fence" is (spaces and tabs, or any white space) | `lv-core task.rs:51`, `refs.rs:131` |
| 15 | An imported block with properties and no text starts with an empty line | `lv-import logseq.rs:203` |
| 16 | A name like `+12026-01-06` would count as a journal, by reading the date library | `lv-core refs.rs:494` |

### The editor, small
| # | Fault | Evidence |
|---|---|---|
| 17 | On a low screen the message box can cover the row you type in | `bar.rs:276` |
| 18 | A background save that fails scrolls the page back to the cursor | `app.rs:391` |
| 19 | `PageUp` / `PageDown` in the page column move one box; in the Tasks box they jump out of it | `editor.rs:1705` |
| 20 | `End` on a wrapped row that continues below stops one character early. A test fixes it so | `outline.rs:145` |
| 21 | The column remembered for `↑` `↓` is kept by keys that do nothing (`Ctrl-C`, a refused `Tab`) | `editor.rs:961` |
| 22 | A renamed page loses its undo steps and cursor, with no message | `editor.rs:424` |
| 23 | After a merge typed in another case, the open page is offered as a recent page under the typed spelling | `editor.rs:538` |
| 24 | A page you opened, wrote in, emptied and left in one visit gets `Removed page …`; the manual can be read the other way | `editor.rs:2316` |
| 25 | A stored empty block (one with blocks under it) opens with `u`, a click on its dim row or a reference; `Ctrl-B` refuses every block with no text | `editor.rs:991` |
| 26 | If Cmd+Z is set to another action in `[keys]`, the built-in Cmd+Z undo is gone. A test fixes it so; the rule map says "always" | `editor.rs:1363` |

### Lists and search
| # | Fault | Evidence |
|---|---|---|
| 27 | Search finds a journal that has a block, even an empty one; the comment says "has text". Not known to be reachable from the editor | `lv-store search.rs:85` |
| 28 | The journals list draws a day normally when its journal is stored, also one that is only referenced and has no text | `ui.rs:185`, `lv-store lib.rs:396` |
| 29 | A search word of 1 or 2 characters ignores case for English letters only; longer words and page names do it in every script | `lv-store search.rs:177` |
| 30 | Text results that tie are ordered by name in byte order (capitals first); linked references use the key | `lv-store search.rs:243` |
| 31 | The Tasks count is every block that links to the state. The state's page can show fewer boxes: a task under a task of the same state is inside that box | `backend.rs:725` |
| 32 | The count of pages before a name reads every page of the graph. Right result; speed only | `lv-store lib.rs:430` |

### Files and start
| # | Fault | Evidence |
|---|---|---|
| 33 | A path given with a literal `~/` (quoted in the shell) for an existing database gets the Create form, which then refuses | `main.rs:58` |
| 34 | A password of only spaces counts as an empty field | `app.rs:95` |
| 35 | A default database folder that already exists keeps its permissions; only a folder the app makes is private | `config.rs:515` |
| 36 | If the app is killed after a save emptied the open page, the empty page row stays until that page is opened and left again | `lv-store write.rs:540` |
| 37 | On Linux with no clipboard command, the message names only `wl-copy` | `backend.rs:848` |

### Found while testing the options screen
| # | Fault | Evidence |
|---|---|---|
| 40 | The options screen cuts its own message: `A custom colour is changed in config.tom`. The box is two columns too narrow for it. It is shown when nothing is written. Open | `ui.rs:906` |

**Your answer while we discussed it:** "when ever you are updating the config.toml Just say config.toml updated". **Done:** every change that is written shows `config.toml updated` in the message box.

### No effect on what you see
| # | Fault | Evidence |
|---|---|---|
| 38 | A refused undo step still marks the box unsaved, so it is saved once more unchanged | `editor.rs:1596` |
| 39 | A rename to the same name is refused twice with two texts: the editor's `That is the current name`, and the store's text about brackets, which is never shown | `lv-store write.rs:158` |

---

## 6. The rule map
- **Five copies are not listed under "Also written in".** Adding them takes the count over `MAX_COPIES` (47), which only you may raise. **Rec.: for each, either make it call the owner, or accept the copy and remove another.**

| Rule (row) | The unlisted place |
|---|---|
| A task is a block that links to a state | `lv-import logseq.rs`, the `NOW` to `DOING` check |
| A page is under another when… | `ui.rs::child_row` splits a name at `/` |
| A block has one id | `lv-store integrity.rs::check` checks it again |
| The key map | `editor.rs::key` handles `Ctrl-F` and the NAV `h` |
| What a link is… nothing inside code | `lv-core task.rs::next_state` has its own code-fence check (fault 14) |

- **`outline.rs::blocks_from_rows` is listed as a mirror,** but it is the only code that leaves out empty blocks at the end. It belongs under "Decided in".
- **The map test accepts a name that stands only in a comment** (`map.rs:71`). It should look for the item itself.
- **Two readers of headings disagree:** the manual coverage test takes `## ` lines inside code blocks and misses `####`; the map test does neither (`e2e-tests/tests/manual.rs:15`). Nothing fails today.

---

## 7. Tests
**Missing, where it matters:**
- **One write is one transaction.** No test makes a save or a rename fail halfway. Only import has one.
- **Where the data goes.** The `HOME` fallback, an empty `XDG_DATA_HOME` and a `~/` path have no test. The fix for the empty variable in spec 0012 is untested.
- **Search in other languages.** Block text is tested in English only; page names with `Ω`.

**End-to-end tests of the options screen** (your words: "We need e2e test cases for option settings."). **Done.** All 20 settings are changed there by a test now: `options_wrap_and_colours` and `options_keys` cover the twelve that were missing, an allowed redo key, a new start, and a colour written by hand.

**Weaker than their comment:**
- `lv-store search.rs`, `the_hottest_blocks_are_offered`: said "two in one block count once" and never checked the count. **Done.**
- `flows.rs`, `blocks_are_suggested_while_typing_a_reference`: said "the one made last comes first" and sorted the list before comparing. **Done.**
- The closing check of the end-to-end tests looks only for blocks of 8 bytes or more, of one page.

---

## 8. A core a GUI can use

### Your words
- "0014 should talk about entire GUI because, then we can also support images. normal people can use it too."
- "but that also means in 0013 we need to make out database interface so clean that its easier to make a gui of this tui"

### Goal
A second program, the GUI of spec 0014, uses the same code as the terminal app for everything that is not drawing and input. Both then behave the same: one rule, one place, also across two apps.

### What is there now
| Part | Where | Tied to the terminal? |
|---|---|---|
| Text rules: blocks, links, tasks, names | `lv-core` | No |
| The encrypted database | `lv-store` | No |
| Import | `lv-import`, `lv-edn` | No |
| The worker and its messages: one `Effect` in, one `Reply` out | `log-vault`, `backend.rs` | No, but it is inside the terminal app's crate |
| Editing a list of blocks; undo; links of a block; suggestions | `log-vault`: `outline.rs`, `history.rs`, `links.rs`, `suggest.rs` | No, same |
| The editor: what a key does, which page is open, the cursor, waiting keys, saving | `log-vault`, `editor.rs` (2,400 lines) | Yes: it takes terminal key events, and counts in rows and columns of the screen |
| Settings | `log-vault`, `config.rs` | A little: the colours are the terminal's type |
| Search screen, options screen, the bar, drawing | `search.rs`, `options.rs`, `bar.rs`, `ui.rs` | Yes |

So the database side is clean already. What a GUI can't reuse today is the editor, and that is where most rules of behaviour live.

### Proposal, in three steps
Each step leaves the terminal app working and all tests passing. No behaviour changes.

1. **A new crate `lv-app`, without `ratatui`.** Move into it the worker (`backend.rs`: `Effect`, `Reply`, `Session`), `outline.rs`, `history.rs`, `links.rs`, `suggest.rs`, and the parts of search and settings that are not drawing. The terminal app calls it. This is moving files, and it makes the compiler prove that these parts need no terminal.
   - **New crate to name:** `lv-app` is ours. It adds no outside dependency.
2. **Actions in place of keys.** Today the editor asks "which key was pressed?". Split it in two:
   - the terminal app turns a key or a click into an **action**: `NewBlock`, `Indent`, `Undo`, `MoveCursor(Down)`, `OpenLink`, `Rename`, `OpenPage(name)`…
   - the editor in `lv-app` takes actions and gives back effects, as it does now.
   A GUI turns its own keys, clicks and menus into the same actions. The key map stays in the terminal app; the GUI has its own.
3. **Screen sizes out of the editor.** Today the editor knows rows and columns (where a line wraps, how many rows a page key moves, what a click at x, y hits). A GUI counts in pixels. The editor should ask the front end for "the row above on screen" and "what is at this point", or work in whole lines and let the front end do the rest.
   - This is the hardest step. It should be designed only when spec 0014 says which kind of GUI it is.

### What it means for the faults above
- The copies in section 6, and fault 13 (a typed `- ` decided in the editor again), are the kind of thing a second front end would copy a third time. They should be merged into their owners before step 2.
- Faults 3 and 4 of section 5 (errors while a page opens, the quit path) are in the code that step 2 moves. Fixing them first is cheaper than fixing them twice.

### Questions
1. **Is step 1 alone worth doing now,** before the GUI is decided? I recommend yes: it is small, changes no behaviour, and shows what is really shared.
2. **Steps 2 and 3:** do them before the GUI starts, or together with its first screen? I recommend together: an interface designed without its second user is usually wrong.
3. **The rule map** would get a row for the boundary: "nothing in `lv-app` knows the terminal". The compiler keeps it, since the crate has no `ratatui`.
