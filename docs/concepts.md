# Concepts

How log-vault works and why it is built this way. This is the lasting reference; `docs/specs/` is only a development log.

## The words

| Word | Meaning |
|---|---|
| **Database** | One encrypted file, one password. Holds every graph. |
| **Graph** | A named collection of pages, like a Logseq graph. Graphs never share pages or references. |
| **Page** | A named document made of blocks. Names are case-sensitive: `[[Rust]]` and `[[rust]]` are two pages. |
| **Journal** | A page whose name is a date, `YYYY-MM-DD`. One per day. Can't be renamed. |
| **Block** | One entry of a page: a `- ` bullet, its extra lines, and its child blocks. |
| **Reference** | `[[Page name]]` inside a block. It links that block to the page. |

---

## Blocks: how text becomes data

A page is not stored as text. It is stored as a tree of blocks, one database row each. The editor shows the blocks as text, and turns the text back into blocks when it saves.

The rules:
1. A line starting with `- ` starts a new block.
2. A line **without** `- ` is one more line of the block above it. It never starts a block, whatever its indentation.
3. Indentation only matters on `- ` lines: 2 spaces (one `Tab` press) deeper = a child of the block above.

The app never changes your text while you type. When you open the page again, it shows the same blocks in a tidy form. That tidy form is the true meaning of what you typed. Examples (all checked against the code):

#### Examples

**Text without `- ` at the top** becomes a block.
```
You type:                  Next time you open the page:
went running               - went running
felt good                    felt good
```
That is **one** block with two lines, not two blocks.

**A line without `- `** joins the block above, indented or not.
```
You type:                  Next time you open the page:
- standup at 10            - standup at 10
moved to 11                  moved to 11
```
One block: "standup at 10 / moved to 11".

**`- ` indented by 2 spaces** is a child block.
```
You type:                  Next time you open the page:
- standup                  - standup
  - ask [[Alice]]            - ask [[Alice]]
  about rent                   about rent
```
"about rent" has no `- `, so it joins the block above it: the child "ask [[Alice]]", not "standup".

**Too much indentation** is cut to one level deeper than the block above.
```
You type:                  Next time you open the page:
- standup                  - standup
      - deep                 - deep
```

**The space after `-` is required.** Without it, it's not a new block.
```
You type:                  Next time you open the page:
- milk                     - milk
-eggs                        -eggs
```
One block: "milk / -eggs". Write `- eggs` for a second block.

**Blank lines between blocks** are dropped.
```
You type:                  Next time you open the page:
- milk                     - milk
                           - eggs

- eggs
```

#### What a block is in the database
The `- ` and the indentation are **not** stored. A block row holds only its own text (all its lines), which block is its parent, and its position among its siblings. The `- ` and the indentation are drawn again every time the page is shown. That is why the text always comes back tidy: there is only one way to draw a given tree.

---

## References: how pages come to exist

- Writing `[[Alice]]` in a block and saving creates the page *Alice* if it doesn't exist. Nothing else is needed.
- The name inside `[[ ]]` is trimmed. It can't contain `[`, `]` or a line break.
- `[[ ]]` inside `` `inline code` `` or inside a ```` ``` ```` fenced code block is not a reference. It is just text.
- `[[2026-12-01]]` references that day's journal, which creates it if needed. A reference can create a journal for a future date too.

### The reference index
Every block's references are also stored in a separate table: one row per (block, page it references). It is updated in the same write as the block itself, only for blocks whose text changed.

This is what makes everything else fast. "Which blocks mention *Alice*?" is one lookup in the index, not a scan of every block in the graph. Linked references, rename and page clean-up all use it.

The index is a copy of what the text says, so it can drift if there is a bug. Debug builds re-read every block after every write and check that the index matches exactly (see *Integrity*).

---

## Journals

- A journal is simply a page named by a date. `is_journal` is stored with the page so lists can filter on it, but it always follows from the name.
- **Today's journal opens on start.** It is today when the app started; it does not roll over at midnight.
- **An empty day is not stored.** Opening a day creates nothing. The page row is written only when you type something into it (or a reference names it). Walk back through a hundred empty days and the database doesn't change.
- **Journals can't be renamed,** and no page can be renamed to a date. A date name always means "that day".

### The journals list (left)
The list has **one row per day**, newest at the top, going back without end. It is not a list of stored journals: each row is computed from the date (top row minus row number), so building it costs nothing, however far back you scroll.

- The top row is today, or the newest stored journal if one is later than today (e.g. created by `[[2027-01-01]]`).
- Days with something written are drawn normally; empty days are dim.
- To know which days in view are written, the app asks the database for the stored journals **between the first and last date on screen** — one small query. Dates in `YYYY-MM-DD` sort the same way as text, so this is a plain range lookup on the page-name index.
- Writing on a past day: go to it with the arrows, press `Enter`, type. It is stored on the first save.

---

## Pages and the pages list (right)

- The right list holds every page that is not a journal, A→Z.
- **Only the rows on screen are loaded.** The app asks for "rows *top* to *top + height*" of the A→Z list (`LIMIT`/`OFFSET` on the page-name index), plus the total count. With 10 pages or 50,000, the list holds only what fits on screen.
- Moving `↑` / `↓` in the list asks the database for the page right before or after the open one. So every page can be reached even though the list never holds them all, and the visible window follows you.
- The lists are refreshed after every save and page change, with the same window. A page that appears or disappears shows up at once.

### When a page exists
**A page exists only while it has its own text or something references it.**
- Own text = at least one non-empty block.
- References = at least one row in the index pointing at it.

When a save removes a page's last reference or last text, the page is deleted **in the same write**. Only pages that just lost something are checked, not the whole graph.

- **The page you have open is never deleted while you are on it.** You may be clearing it to retype it. It is checked when you leave.
- **Removals are announced** in the status bar: `Removed page "Alice": no content, no references`.
- **Except** pages created during this visit to the page you are editing. Typing `[[Ali` then `[[Alice]]` may briefly create *Ali*; it disappears silently. Journals are also removed silently: an empty day is not news.

There is no "delete page" command: a page goes away when it is no longer used.

---

## Linked references

Below a page's own text, the page shows every block elsewhere in the graph that references it.

- Each one is shown with its child blocks, under the name of the page it lives in.
- Journals come first, newest first; then other pages, A→Z.
- If a block and one of its children both reference the page, only the outer one is listed. The child is already inside it.
- Blocks of the page itself are not listed.

### Each one is its own editor
The page area is a stack of separate editors, each in its own box: the page's own text first, then one box per linked reference. When you edit a linked reference, **the change goes into the original block**, e.g. in the journal where you wrote it. Nothing is copied into this page.

How the app knows which block to write: when the page loads, the database worker gives each linked reference a key and remembers which block that key stands for. Saving the box sends the key and the new text; the worker replaces just that block and its children. The other blocks of that journal are not rewritten.

- A linked reference stays on screen while you are on the page, even if you edit the `[[reference]]` out of it.
- Emptying a linked reference deletes the block from its source page, but only once you move off it.

---

## Rename and merge

- Renaming *Alice* to *Alicia* rewrites `[[Alice]]` to `[[Alicia]]` everywhere in the graph. It finds those blocks through the reference index, so only blocks that really mention *Alice* are read and written.
- Exact, case-sensitive matches only. References inside code are left alone.
- **If *Alicia* already exists, the pages are merged** after you confirm: *Alice*'s blocks move to the end of *Alicia*, keeping their identity, all references point to *Alicia*, and *Alice* is deleted.
- All of it is one transaction: you never see half a rename.

---

## Saving

- **Automatic.** About 0.8 seconds after you stop typing, and also when you change page, enter NAV, follow a link, or quit.
- **In the background.** Saves run on a separate worker thread, one after another, in order. You can keep typing while a save runs; the next save compares against the finished one.
- **Only what changed is written:**
  1. The page's own text is turned back into blocks.
  2. These are compared with the blocks stored last time (see *Block identity*).
  3. Unchanged blocks are not touched at all. Changed ones are updated; new ones inserted; missing ones deleted.
  4. The reference index is updated only for blocks whose text changed.
  5. Only pages that lost a reference are checked for removal.
- **Quit saves first.** If that save fails, the app stays open and says why; `Ctrl-Q` again quits without saving.

Known gap: if you type without ever pausing, nothing is saved until you pause, move, or quit.

### Block identity
Every block has a permanent id. Ids matter: linked references point at them, and later features (`((block references))`) will too.

The page's own text is edited as plain text, so on save the app has to work out which new block is which old block:
- **Unchanged blocks** are found by matching equal text in order, and keep their id.
- **An edited block** keeps its id when it sits between two matched blocks with one-for-one changes around it. Editing one line of a block keeps its id.
- **Anything else** (a block moved by cut and paste, a block that was split in two) gets a new id.

No text is ever lost by this; at worst a moved block gets a new id. Linked references are exact: each box is tied to one block id, with no guessing.

---

## The database, and why it is built this way

### One encrypted file
Logseq keeps one Markdown file per page. Each file name, size and modified time is visible to the operating system, backups, and search indexes, even if the contents were encrypted: they show which days you wrote on and how much.

log-vault keeps **everything in one SQLCipher file**. SQLCipher encrypts the whole database file: text, page names, dates, the index, everything. Outside the file, only its total size and last change are visible.

- The password is never stored. A wrong password simply fails to decrypt the file; the app can't tell it apart from a file that isn't a log-vault database, and says so.
- The file is created readable only by you (`0600`), in a folder only you can open (`0700`).
- SQLite's temporary data is kept in memory, not in temp files. The short-lived rollback file SQLite writes next to the database during a write is encrypted too.
- Our copies of the password are wiped from memory after use. Password fields are our own small input, not the text editor, because the text editor keeps undo copies.
- There is no state file outside the database. Even "which graph did I use last" is stored inside it.

### The tables
```
graph      id, name (unique)
page       id, graph, name, is_journal          name unique per graph
block      id, page, parent, position, content
block_ref  block, page                          the reference index
meta       key, value                           "this is log-vault", schema version, last graph
```

### Why blocks are rows, not page text
Linked references, rename and merge all work on **single blocks**. With rows, each is a small targeted write:
- editing a linked reference rewrites one block (and its children) in the journal, not the whole journal;
- renaming *Alice* rewrites only the blocks that mention *Alice*;
- merging moves block rows to another page without touching their text.

With pages stored as text, each of these would mean loading, re-parsing and rewriting whole pages.

### Why `parent` and `position`, not indentation
The tree is stored directly: each block points at its parent and has a position among its siblings. So:
- there is exactly one order, and it can't be ambiguous (positions are unique per parent);
- moving a block under another is one changed row;
- the text form (`- `, indentation) is generated, so it can never disagree with the data.

### Why ids are never reused
Ids count up and are never handed out again. A stale reference to a deleted block can never land on a different, newer block.

### Why the reference index is a table
Without it, every linked-reference view, rename and page clean-up would re-read every block of the graph. With it, each is a lookup. The cost is keeping it exact, which the integrity check guards.

### What makes the lists fast
`page` has a unique index on (graph, name). It serves every list query: the journal date range, the A→Z window of pages, and "how many pages come before this one". The app never loads all pages at once.

Current limit: a page's linked references are all loaded when the page opens. A page referenced from thousands of blocks loads them all.

---

## Integrity: the rules that must always hold

1. A page exists only while it has non-empty text or a reference (the open page waits until you leave it).
2. The reference index equals what re-reading every block's text gives.
3. No orphans: every block is in an existing page, its parent is in the same page, every reference points at an existing block and page, and nothing crosses graphs.
4. Trees are sound: no cycles, and sibling positions are unique.
5. Every write is one transaction. A crash leaves the old state or the new state, never half.

How this is checked:
- An integrity check re-reads the whole graph from scratch and verifies rules 1–4.
- Debug builds run it after **every** write and stop at once if a rule is broken.
- Tests run hundreds of random sequences of edits, renames, merges and reference changes, checking after each step.

---

## EDIT and NAV

- **EDIT:** typing goes into the box with the cursor.
- **NAV:** `Esc` from EDIT. The screen is three columns: journals, the page, pages. `←` `→` choose a column, `↑` `↓` move in it: day to day, box to box, page to page. `Enter` or `Esc` goes back to writing.

`Esc` is the only mode key. Key details are in `docs/manual.md`.
