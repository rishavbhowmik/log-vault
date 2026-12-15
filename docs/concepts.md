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

## Blocks: how you write them

A page is a tree of blocks, one database row each. Each block is a row on screen that you type into directly. The `- ` in front of a block is drawn by the app: you never type it and it is never stored.

| You press | What happens |
|---|---|
| `Enter` | A new empty block on the row right below. The text is **not** split, wherever the cursor is. |
| `Shift+Enter` | A new line inside the same block. |
| `Tab` / `Shift+Tab` | The block and its children go one level deeper / back. |
| `Backspace` at the start of a block | It joins the block above. Its children stay. |
| `Delete` at the end of a block | The block below joins it. |

**Where `Enter` puts the new block.** Always on the row right below. If the block has children, that row is its first child; otherwise it is its next sibling. (A sibling placed right below a block with children would take those children over.)

**Shift+Enter needs help from the terminal.** Old-style terminals send the same thing for `Enter` and `Shift+Enter`. At start the app asks the terminal for the newer key reports that tell them apart; where the terminal has none, `Alt+Enter` and `Ctrl-J` do the same job.

### `- ` still means "a block"
A line starting with `- ` can't exist inside a block. That one rule covers typing, pasting and importing:

- **A line that is only `-`** counts as an empty block too. If you leave a lone `-` on a line of a block, it is saved as an empty block below, and the `-` is gone when the page is opened again.
- **Typing `- ` at the start of a line** (after `Shift+Enter`) turns that line, and the lines after it, into a new block below. On a block's first line the `- ` simply disappears: it is already a block. The space is what counts: `-eggs` is plain text.
- **Pasting:** the pasted lines go into the block you are in, as lines. From the first pasted line that starts with `- `, the rest is read as blocks (rules below) and placed after the block and its children.
- **Importing** reads text the same way.

#### How text is read as blocks
Used for pasted `- ` lines and for imports. All examples are checked against the code.
1. A line starting with `- ` starts a new block.
2. A line **without** `- ` is one more line of the block above it, whatever its indentation.
3. Indentation only matters on `- ` lines: 2 spaces (or a tab) deeper = a child of the block above.

```
Text:                      Blocks:
- standup                  - standup
  - ask [[Alice]]            - ask [[Alice]]
  about rent                   about rent
```
"about rent" has no `- `, so it joins the block above it: the child "ask [[Alice]]", not "standup".

```
Text:                      Blocks:
- standup                  - standup
      - deep                 - deep
```
Too much indentation is cut to one level deeper than the block above.

```
Text:                      Blocks:
- milk                     - milk
-eggs                        -eggs
```
One block, "milk / -eggs": without the space it is not a marker.

```
Text:                      Blocks:
- milk                     - milk
                           - eggs
- eggs
```
Blank lines between blocks are dropped.

#### What a block is in the database
The `- ` and the indentation are **not** stored. A block row holds only its own text (all its lines), which block is its parent, and its position among its siblings. The `- ` and the indentation are drawn again every time the page is shown.

---

## The editor, in detail

log-vault has its own small text editor. A ready-made one (`tui-textarea`) was used before, but it can't wrap lines, and it keeps one undo list per text box, while here a page is many blocks with one undo for all of them. Everything below is how the editor behaves, rule by rule. The code is in `outline.rs` (edits on blocks, no state), `history.rs` (undo) and `editor.rs` (keys, cursor, screen).

### What the editor holds
- **Sections.** The page area is a stack of boxes: first the page's own blocks, then one box per linked reference. Each box is a *section*: a list of blocks.
- **Rows.** Each block is a row: its depth (0 = top level) and its text. The text may have several lines, split by line breaks. It never holds the `- `.
- **Never empty.** A section always has at least one block. An empty page is one empty block, ready to type into.
- **The cursor** is a place: which section, which block, and where in the block's text. There is one cursor for the whole page.
- **The selection** is a second point in the same block, set when you start selecting. What lies between it and the cursor is selected.

### How a block is drawn
```
│ - first block of the page, long enough that it   │
│   goes on to a second row                        │
│   - a child: 2 columns deeper per level          │
│     a second line of the child (Shift+Enter)     │
```
- Each level of depth indents by 2 columns. The `- ` is drawn before a block's first row only; its other rows line up with its text.
- **Deep blocks keep room to type.** Indentation stops growing once a block would have fewer than 10 columns for its text. Deeper blocks are drawn at that same indentation, but keep their real depth.
- **Width of characters:** a wide character (Chinese, Japanese, most emoji) takes 2 columns, a tab is shown as one space.

### Long lines: wrapped or cut
Four settings, in `[wrap]` or on the options screen:

| Setting | Default | What it does |
|---|---|---|
| `blocks` | on | Blocks you are not typing in |
| `focused_block` | on | The block with the cursor |
| `titles` | off | Page names in the box titles |
| `pages_list` | off | Page names in the pages list (right) |

- **Wrapped:** a line too long for the page continues on the next row. It is broken after the last space that fits, so words stay whole. A word longer than the whole row is broken where the row ends.
- **Not wrapped:** the text is cut at the edge and ends in `…`, so you can see there is more. This is the same for blocks, box titles and the pages list.
- **Not wrapped, the cursor's block:** instead of `…`, the line scrolls sideways so the cursor stays in view.
- Wrapping only changes the screen. The stored text is the same either way.
- **Titles:** with `titles` on, a long page name in a box title goes on to more rows.
- **Pages list:** with `pages_list` on, a long name goes on to more rows, lined up after the `▶`. The journals list has only dates, which always fit.

#### How the pages list wraps without loading more
The pages list never loads the whole graph: it fetches one name per row on screen (see *What makes the lists fast*). When names wrap, those names take more rows than there are, so not all of them are drawn. The list then starts as late as needed to show the open page in full, and always starts at the beginning of a name. Clicking a row opens the name that row belongs to. `PageUp` / `PageDown` still move by as many names as the list has rows, which with wrapping can be more than one screenful.

### Typing
- A character goes in at the cursor. If text is selected, it replaces the selection.
- **`- ` at the start of a line** is the one special case. When you type a space and everything before the cursor on that line is `-` (spaces before the `-` are allowed):
  - on the block's **first line**, the `-` is removed: the block already is one.
  - on a **later line**, that line and every line after it in the block become a new block, right below. The cursor goes to its start.
- `-` followed by anything but a space is plain text.

### Making and changing blocks
| Key | Rule |
|---|---|
| `Enter` | Makes an empty block on the row right below and moves the cursor there. If the block has children, the new block is its first child; otherwise its next sibling. The text is never split, even with the cursor in the middle. |
| `Shift+Enter` (`Alt+Enter`, `Ctrl-J`) | A line break at the cursor. The block gets one more line. |
| `Tab` | The block goes one level deeper, together with all its children. It becomes the last child of the block above it at its own level. Not possible for the first block of a box, or a block already one level deeper than the block above. |
| `Shift+Tab` | The block goes one level up, together with its children. Not possible at the top level. Blocks below it that were its siblings stay where they are, so they become its children. |
| `Backspace` at the start of a block | The block joins the block above: its text is added to the end of that block's text, with no space between. The cursor goes to where the two meet. The joined block's children stay where they are on screen, now under the block above. Nothing happens at the start of a box's first block. |
| `Delete` at the end of a block | The block below joins this one, by the same rule. Nothing happens on a box's last block. |

Why joining keeps the children: deleting a line of text should never delete a whole subtree you didn't select.

**Joining never crosses boxes.** A block of the page can't join a linked reference, and the other way round: they are stored on different pages.

### Moving the cursor
| Key | Rule |
|---|---|
| `←` / `→` | One character. At the start of a block, `←` goes to the end of the block above; at its end, `→` goes to the start of the block below. |
| `↑` / `↓` | One row on screen. In a wrapped block, that is the next row of the same block. On a block's first / last row, it goes to the nearest row of the block above / below. |
| `Home` / `End` (`Ctrl-A` / `Ctrl-E`) | Start / end of the row on screen. In a wrapped line, that is the wrapped row, not the whole line. |
| `PageUp` / `PageDown` | As many rows as the page area is high. |
| Mouse click | Puts the cursor where you clicked. Clicking a `[[reference]]` opens its page instead. |

- **`↑` and `↓` keep their column.** Moving through a short row and on to a long one, the cursor comes back to the column it started in. Any other key forgets that column.
- **Blocks and boxes read as one document.** The arrows cross from one block to the next, and from the last block of a box into the first block of the next box. Moving into another box saves the box you leave.
- The page scrolls by itself to keep the cursor in view. The mouse wheel scrolls 3 rows at a time.

### Selecting, copying, pasting
- **`Shift` + any arrow, `Home` or `End`** selects from where the cursor was. The selection stays inside one block: at the block's first or last row, `Shift+↑` / `Shift+↓` goes to the block's start or end, and `Shift+←` / `Shift+→` stop at the block's edges.
- Any move without `Shift` ends the selection.
- **`Ctrl-C`** copies the selection, **`Ctrl-X`** cuts it, **`Ctrl-Y`** pastes. With nothing selected, `Ctrl-C` and `Ctrl-X` do nothing.
- **Typing, `Backspace` or `Delete`** with a selection removes the selected text first. `Backspace` and `Delete` then stop: they only remove the selection.
- **This clipboard is the app's own,** kept in memory and gone when you quit. It never goes to the system clipboard, because journal text must not leave the database without you choosing to.
- **The terminal's paste** (`Cmd+V` on a Mac, right-click in many terminals) also works, in EDIT mode. In a one-line field (password, rename, new graph) the first pasted line goes into the field. In NAV mode a paste does nothing, so pasted letters can't act as keys. The text arrives in one piece, so it is pasted, not typed key by key. Then `- ` lines become blocks and the line breaks stay, which typing it in could not do.

### Pasting: the rules
The same for the app's clipboard and the terminal's paste.
1. Windows line breaks (`\r\n`) become plain line breaks.
2. Lines up to the first line that starts with `- ` (spaces before it are allowed) go into the block at the cursor, as lines of that block.
3. From that line on, the text is read as blocks (*How text is read as blocks*, above). The new blocks go after the block and all its children. Their depth counts from the block's depth: a pasted top-level block becomes its sibling.
4. **Pasted into an empty block** with no children: the first pasted block takes its place instead of going after it.
5. The cursor ends at the end of the last pasted text.

```
Block before:   - top
                  - child
Pasted:         " x\n- one\n  - two"
Block after:    - top x
                  - child
                - one
                  - two
```

### Deleting
| Key | Rule |
|---|---|
| `Backspace` / `Delete` | One character before / after the cursor; at a block's edge, a join (above). |
| `Ctrl-K` | From the cursor to the end of the line. At the end of a line, the line break, so the next line joins this one. At the end of a block, nothing. |

### Undo and redo, step by step
(Why it is built this way: *Undo and redo*, below.)
- **A run of edits is one step.** Typing several characters in a row is one step; so is pressing `Backspace` several times.
- **A run ends** when you pause for about 0.8 seconds, move the cursor (keys or mouse), move into another box, change from typing to deleting or back, or leave the page.
- **Changes to the blocks are always one step each:** `Enter`, `Tab`, `Shift+Tab`, a join, a typed `- `, a paste, a line break.
- **What a step holds:** only the blocks that changed, as they were and as they became, and the cursor before and after. Unchanged blocks before and after the change are not copied.
- **Undo** puts the old blocks back and the cursor where it was before the edit. **Redo** puts the new blocks back and the cursor where it was after.
- **A new edit after an undo** clears what could be redone, as in every editor.
- **Steps in linked-reference boxes** are part of the page's undo. Undo moves the cursor to that box, and the box is saved as usual.
- **Safety check:** before undoing, the step checks that the blocks still look the way it left them. If not (the page was changed from elsewhere), nothing is changed, and that page's steps are dropped.

### Saving while you write
- A save happens about 0.8 seconds after you stop typing, when you press `Esc`, when the cursor moves into another box, when you change page, and when you quit.
- Only boxes that changed are saved. Each box is saved to its own page.
- **Empty blocks at the end of a box are not saved.** They are only a place to type. An empty block between two others is kept.
- An emptied linked-reference box is saved only when you leave the page (see *Linked references*).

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
- Emptying a linked reference deletes the block from its source page, but only when you leave the page. Until then the empty box stays, so you can retype it or undo.
- The delete happens in the save just before leaving. If the leaving then doesn't happen (there was no page to go to, a rename was refused, the quit save failed), the block is already deleted, so its empty box is taken off the page. The page's undo steps are dropped with it.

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
  1. The page's blocks are sent to the database worker.
  2. These are compared with the blocks stored last time (see *Block identity*).
  3. Unchanged blocks are not touched at all. Changed ones are updated; new ones inserted; missing ones deleted.
  4. The reference index is updated only for blocks whose text changed.
  5. Only pages that lost a reference are checked for removal.
- **Quit saves first.** If that save fails, the app stays open and says why; `Ctrl-Q` again quits without saving.
- **Empty blocks at the end of a page are not stored.** They are only a place to type.

Known gap: if you type without ever pausing, nothing is saved until you pause, press `Esc`, change box or page, or quit.

### Block identity
Every block has a permanent id. Ids matter: linked references point at them, and later features (`((block references))`) will too.

A save sends the page's blocks as text, and the database works out which new block is which old block:
- **Unchanged blocks** are found by matching equal text in order, and keep their id.
- **An edited block** keeps its id when it sits between two matched blocks with one-for-one changes around it. Editing one block keeps its id.
- **Anything else** (a block moved, joined, or brought back by undo after its deletion was saved) gets a new id.

No text is ever lost by this; at worst a block gets a new id. Linked references are exact: each box is tied to one block id, with no guessing.

---

## Undo and redo

`Ctrl-Z` undoes, `Ctrl-R` redoes. Both keys can be changed. `Cmd+Z` and `Cmd+Shift+Z` always work as well, where the terminal sends them.

- **Undo covers the whole page**, not one block: typing, new blocks, joins, indents, pastes, and edits made in linked-reference boxes.
- **One step is one run of typing.** A pause, moving the cursor, switching between typing and deleting, or any change to the blocks themselves (Enter, Tab, join, paste) starts a new step.
- **A step stores the blocks it changed, before and after**, and where the cursor was. Undo puts the "before" back. Nothing is replayed backwards, so undo can't drift from what you saw.
- **Each page keeps its own steps until you quit.** Go to another page, come back an hour later, and undo still takes back your last edit there. The cursor is where you left it, too.
- **If the page was changed from elsewhere** while you were away (a rename rewrote a reference, a merge, an edit through a linked reference on another page), its steps no longer fit. They are dropped, and the first undo says so. Text is never guessed at.
- An edit made through a linked reference belongs to the page you were on when you made it.
- The newest 1,000 steps per page are kept.

### Why this lives in memory, not in the database
Undo steps, cursor positions and scroll positions are forgotten when you quit. They would be reset at the next start anyway, so a table would add a database write for every keystroke and cursor move and gain nothing. And undo steps hold text you deleted: in memory it is gone when the app closes, in a table it would stay in the file.

### Ctrl-Z and Cmd+Z
A terminal app only gets a Cmd key if the terminal passes it on. So there are two sets of keys:

- **`Ctrl-Z` / `Ctrl-R`: the keys that are set.** Ctrl keys reach the app in every terminal. They can be changed, in `[keys]` or on the options screen, to Ctrl, Alt or Cmd with a letter. `Ctrl-Shift-Z` is not offered for redo, because most terminals send the same thing for it as for `Ctrl-Z`. Shift is allowed with Cmd only: a terminal that sends Cmd keys also says whether Shift was down.
- **`Cmd+Z` / `Cmd+Shift+Z`: always on.** They are checked after the keys that are set, so they never get in the way, and on a Mac they are what your hands expect.

**When Cmd reaches the app.** At start the app asks the terminal for the newer key reports (the same ones that tell `Shift+Enter` from `Enter`). A terminal that has them can report Cmd like any other modifier, but many keep Cmd keys for themselves: tried on a Mac, neither Alacritty nor macOS Terminal passed `Cmd+Z` on. There, use the Ctrl keys, or tell the terminal to send Ctrl-Z for `Cmd+Z` (see the manual). Cmd keys stay available, as built-in keys and as keys you can set, for terminals that do send them. That is also why the set keys stay Ctrl by default: with Cmd as the default, undo would not work at all in those terminals.

### Where the cursor starts
- A page you have visited since starting the app: where you left it.
- A journal, first visit: in a new empty block at its end, ready to write. The same when what was remembered about it was dropped because it changed from elsewhere.
- Any other page, first visit: its first block.

---

## Settings

Settings are in `config.toml` (see the manual), and every one can be changed on the options screen (`o` in NAV mode). A change applies at once and is written to the file at once.

**Your file stays yours.** Only the value that changed is touched. Comments, blank lines, order and spacing stay byte for byte, whichever way the setting was written (`[wrap]` + `blocks = true`, `wrap.blocks = true`, or `wrap = { blocks = true }`). This is why the `toml_edit` crate is used for writing: it reads the file in a form that remembers all of that. A file with a mistake in it is never written over, whether it can't be read as TOML or holds a setting the app doesn't accept. The change then applies until you quit, and the status bar says the file has a mistake. The same happens, with the reason, if the file can't be written.

The config file holds settings only, never journal text, so it is a plain file outside the database.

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

## Import: bringing a Logseq graph in

`log-vault --import <file.edn>` reads a Logseq export into a **new graph**. Only Logseq's file-graph *Export graph → EDN* is read for now (a file that starts `{:version 1 :blocks …}`). More formats can be added later: each one only needs a reader.

### Three steps, three crates
```
file text ──lv-edn──▶ EDN value ──lv-import──▶ pages (name + blocks) ──lv-store──▶ new graph
```
- **`lv-edn`** reads EDN, the data format Logseq exports. It is our own reader with no dependencies. It keeps `#uuid "…"` and `#inst "…"` as written without checking them: an import never uses them, so checking could only make an import fail for nothing. Nesting is limited to 1,024 levels, and the reader is a loop, not recursion, so a hostile file gives an error, not a crash.
- **`lv-import`** turns Logseq's shape into the *common shape*: a list of pages, each a name and blocks, exactly as the editor would store them. It is pure: text in, pages out.
- **`lv-store`** writes the common shape. It knows nothing about Logseq.

### What becomes what
| In Logseq | In log-vault | Why |
|---|---|---|
| Journal `Dec 6th, 2026` (or any Logseq date format) | Journal `2026-12-06` | Journals here are always named by the date. |
| `[[Dec 5th, 2026]]` | `[[2026-12-05]]` | References follow the page. |
| Pages `Rust` and `rust`, `[[RUST]]` | One page, named as first written in the file; every reference rewritten to it | Logseq ignores case in names; log-vault doesn't. |
| Pages `Notes` and `notes` | One page: the first one's blocks, then the second's | Same reason. |
| A block's properties, exported as `{:owner #{"Rishav"} :year "2026"}` | Lines `owner:: [[Rishav]]` and `year:: 2026` at the end of the block | Logseq exports properties apart from the text. They are written back as text so nothing is lost. Values exported as a set were page references in Logseq, so they are here too. Logseq's own `id` and `collapsed` are left out. |
| Page properties | A first block holding those lines | |
| `TODO`, `SCHEDULED:`, `#tag`, `((block ref))` | The same text | log-vault doesn't understand these yet. Kept as text, nothing is lost. |
| Empty blocks without children | Dropped | Logseq leaves many behind. |
| Page name with `[` `]` | `(` `)` | Names can't contain brackets here. |
| A page referenced but never written | Exists while something references it | The normal page rule. |

`[[…]]` inside code is never touched, as everywhere else.

### How journals are found
The export doesn't say which date format Logseq was set to. So every name (pages and references) is tried against each of Logseq's 27 journal title formats. A name matches a format only if it is a real date **and** printing that date in the format gives the name back, so `Dec 6th` (no year) or `Mon, 06-12-2026` (it was a Sunday) are not journals.

The **one** format with the most matching names wins, and only names in that format become journals. One format per file, because `03-04-2026` could be March 4 or April 3: if the file also has `13-04-2026`, it must be day-month. A tie goes to the format Logseq itself tries first. Names already in `YYYY-MM-DD` are journals anyway.

Month and day names are English only; journals titled in another language import as normal pages.

### Why imported text goes through the editor's format
Logseq allows a block's text to contain a line starting with `- `. In log-vault's text form that line starts a new block. If the import stored Logseq's blocks as they are, such a block would silently split the first time you edited the page. So each page is turned into text and parsed back before it is stored. What is stored is exactly what the editor would store, and **opening and saving an imported page changes nothing**.

### Why a new graph, in one transaction
- Import never writes into an existing graph, so it can't damage anything, and importing twice just gives `name` and `name (2)`. The graph is named after the file.
- The whole import is one transaction, like every write. If anything fails, the database is exactly as before.
- The export file is plaintext on disk before we ever see it. The import reads it and writes nothing else outside the database. Delete the export file afterwards.

DB-graph exports (the newer, database-based Logseq) have another shape and are refused with a message.

---

## EDIT and NAV

- **EDIT:** typing goes into the block with the cursor.
- **NAV:** `Esc` from EDIT. The screen is three columns: journals, the page, pages. `←` `→` choose a column, `↑` `↓` move in it: day to day, box to box, page to page. `Enter` or `Esc` goes back to writing. `o` opens the options.

`Esc` is the only mode key. Key details are in `docs/manual.md`.
