# 0008 — Task tracking

Status: built. The answers to the open questions are under *Answers*.

## Goal
- A block is a task when it links to one of four state pages: **LATER**, **TODO**, **DOING**, **DONE**.
- A state is written as in Logseq, as the first word of the block: `TODO buy milk`. A tag or a link works too: `#TODO`, `[[TODO]]`. There is no new kind of data.
- A key moves the block to its next state: Cmd+Enter, as in Logseq, where the terminal sends it, and Ctrl-T everywhere.
- A **Tasks** box on the right, above the pages list, shows the four states and how many tasks are in each.
- Task tracking is on by default and can be turned off on the options screen.

## Words
| Word | Meaning |
|---|---|
| **State** | One of the four pages LATER, TODO, DOING, DONE. |
| **Task** | A block that links to a state page, in any form: `#TODO`, `#[[TODO]]` or `[[TODO]]` in any case, or `TODO` as its first word. |
| **State of a block** | The state of the first state link in its text, left to right. A block with none is not a task. |
| **Task key** | The key that moves a block to its next state. |

## Decisions

### States are pages
1. **A state is a page like any other.** `TODO` and `#TODO` link to the page *TODO*, which comes to exist the way every page does, and goes when nothing links to it. Its linked references list its tasks. Names ignore case, so `#todo` is the same page.
2. **`lv-core` owns the states:** one list, `STATES`, in the order of the box. It also owns `state_of(text)`, which gives the state of a block, and `next_state(text)`, which gives the change the task key makes. They read links with `ref_spans`, so code and fences follow the link rule: `` `#TODO` `` is not a task.
3. **What counts:** any link to a state page, as for linked references. `[[TODO]]`, `#TODO` and the plain word count the same.
   - **The plain word is a link** found by `ref_spans`, so the index, linked references, counts and `Ctrl-]` work with no code of their own.
   - It counts only at the very start of a block, in capitals, followed by white space or nothing. `Todo x`, `TODO: x` and `x TODO` are plain text.
   - It is never rewritten into another form.

### The task key
4. **The cycle is none → TODO → DOING → DONE → none.** LATER is not in the cycle: you type `LATER` yourself. The key on a LATER block gives DOING, as on a TODO block.
5. **What the key writes:**
   - **No state:** `TODO ` goes at the start of the block's text. In a block that starts with a code fence it gets a line of its own, so the fence still works.
   - **A state:** its first state link is replaced by the next state, in the same form: `TODO` becomes `DOING`, `#TODO` becomes `#DOING`, and `[[todo]]` becomes `[[DOING]]`. The link stays where it was in the text.
   - **DONE:** the link is removed, with one space next to it, so `DONE buy milk` becomes `buy milk`. Two words or two lines never join.
   - New states are written in capitals.
   - Other state links in the same block are left as they are.
6. **Where it works:** EDIT mode, on the block the cursor is in. That includes a block in a linked reference. The cursor stays on the same character of the text. A press is one undo step, and the block is saved as after any typing.
7. **The keys:**
   - **Ctrl-T**, which works in every terminal. It can be changed in the config file and on the options screen (`task = "ctrl-t"` under `[keys]`), with the same rules as undo and redo. The task, undo and redo keys must all be different.
   - **Cmd+Enter as well,** when the terminal sends it. No terminal has been tried, and many use it for their own windows. `log-vault --keys` shows what arrives. The app already asks the terminal for these keys (as for Cmd+Z), so nothing new is needed there.
   - A terminal that sends Cmd+Enter as a plain Enter splits the block, as Enter does. The manual says so, next to Cmd+Z, and how to make a terminal send Ctrl-T for it.
8. **Turned off:** the keys do nothing, and the status bar says `Task tracking is off`. Text is never changed. Tags you type are still links and pages.

### The Tasks box
9. **Where:** at the top of the right column, above the pages list, with a border like the other boxes. It is 4 rows tall: LATER, TODO, DOING, DONE, in that order, always all four, even at 0.
10. **Each row:** the state's name and its count, the number on the right: `TODO       12`.
    - The count is the number of blocks in the graph that link to the page: one count on the reference index, which is already indexed by page.
    - Journals and pages alike, done or not. DONE keeps growing.
11. **Opening:** a click on a row, or moving to it in NAV, opens that state's page: its linked references are its tasks. A state with no page opens as an empty page, like a parent with no page.
12. **NAV:** the right column now holds two boxes. `↑` from the first page goes into the Tasks box, `↓` from its last row goes to the first page, and `↑`/`↓` inside it select a row. As in the pages list, a row opens as you move to it. The open page is marked as it is in the pages list.
13. **The counts are refreshed** with the other lists: after every save and every page change.
14. **A short terminal:** if the right column is too short for both, the Tasks box is hidden before the pages list gets smaller than 5 rows.
15. **Turned off:** no Tasks box, and the pages list takes the whole column.

### The setting
16. **One setting, `enabled = true` under `[tasks]`,** in `config.toml`, on by default. It applies to every database, like every other setting, and is changed on the options screen (`Task tracking`). The change applies at once, as with the other settings.

## What does not change
- The tables: no new table or column. A state is a page, and a task is a block with a link.
- Search, tags, and every other kind of link.

## Answers
- **(a) Import from Logseq:** use Logseq's convention, with no `#` needed. Plain text, `#` and `[[ ]]` are all allowed, and all show on the state's page. So the import keeps `TODO buy milk` as it is. Logseq's `NOW` becomes `DOING`. Its other markers (`WAITING`, `CANCELED`, …) stay as text.
- **(b) A DONE block is dim,** except while the cursor is in it.
- **(c) A state page can't be renamed,** not even its case: `A task state can't be renamed`. The store refuses it, also when tracking is off, because it doesn't know the setting. Another page can be renamed to *TODO*, which merges as usual.
- **Databases made before this:** no migration. The schema version becomes 3, because their link index does not hold the plain words. They are refused, unchanged, with the message there already is.

## Known edges
- `## TODO x`, a state after heading marks, is not a task.
- A block that begins `DONE deal` is a task, as in Logseq.
- If the first link ever written is `#todo`, the page is named *todo*. The box still says TODO.

## Overrides
- Spec 0002, the import table row "`TODO`, `SCHEDULED:`, …: kept as text". It holds no longer for the four states, which are tasks now, and `NOW` becomes `DOING`.
- Spec 0007, decision 13: the schema version is 3.

## Docs to update when built
- `docs/concepts.md`: a new section *Tasks*: what a task is, the cycle, why states are pages, and how the counts are read from the reference index. *Settings*: the new setting. *Pages and the pages list (right)*: the box above it. The import table, and the schema version.
- `docs/manual.md`:
  - a new section *Tasks*;
  - the task key in *Writing (EDIT mode)*;
  - the right column in *Editor* and in *Moving around (NAV mode)*;
  - the click on a row in *Mouse*;
  - `[tasks] enabled` and `task` in *Config file*;
  - the Cmd+Enter note next to *Cmd+Z on a Mac*;
  - `Task tracking is off` in *If something goes wrong*.
- `docs/architecture.md`, *Where rules live*:
  - a new row for the states and the cycle, owned by `lv-core` (`STATES`, `state_of`, `next_state`);
  - a new row for the Tasks box and its counts;
  - the key map row gets the task key;
  - the config rows get `tasks` and `task`.

## Tests
- `lv-core`:
  - `state_of` and `next_state` for each step of the cycle, for LATER, and for each form of link and its case;
  - a state link in code is not a task;
  - DONE → none removes the state and one space.
- `lv-core`, a property test: applying `next_state` three times to a block with no state gives TODO, DOING and DONE, and a fourth time gives back the text it started from.
- Store: the counts for the four states, after saves, a delete, and a rename of a page that holds tasks. A state page can't be renamed.
- Import: `NOW` becomes `DOING`; `TODO` stays as written.
- Flows:
  - Ctrl-T on a block cycles it, and the box counts follow;
  - a click on a row opens the state page;
  - `↑` from the top of the pages list reaches the box;
  - a DONE block is dim;
  - with `enabled = false` there is no box, and Ctrl-T leaves the text alone.
- Config: `task = "ctrl-z"` is refused while undo is Ctrl-Z, and `[tasks] enabled` is read and written.
