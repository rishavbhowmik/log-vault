# Concepts

How log-vault works and why it is built this way. This is the lasting reference. The development log (the `specs` folder next to this file) is temporary.

## The words

| Word | Meaning |
|---|---|
| **Database** | One encrypted file, one password. Holds every graph. |
| **Graph** | A named collection of pages, like a Logseq graph. Graphs never share pages or references. See *Graphs*. |
| **Page** | A named document made of blocks. Names ignore case: `[[Rust]]` and `[[rust]]` are one page. A `/` in a name puts the page under another. See *Names ignore case* and *Hierarchy*. |
| **Journal** | A page whose name is a date, `YYYY-MM-DD`. One per day. Can't be renamed. |
| **Block** | One entry of a page: a `- ` bullet, its extra lines, and its child blocks. |
| **Parent**, **children** | The block one level above a block, and the blocks one level under it. For page names, *parent* means the page a page is under (see *Hierarchy*). |
| **The blocks above it**, **the blocks under it** | The parent, its parent, and so on to the top level. The children, their children, and so on. |
| **Block view** | The page area showing one block alone, with the blocks under it. See *Block view*. |
| **Reference** | `[[Page name]]` or `#name` inside a block. It links that block to the page. |
| **Tag** | A reference written as `#name`. Nothing else is different about it. |
| **Block id** | A UUID that belongs to one block for as long as the block exists. See *Block identity*. |
| **Block reference** | `((block id))` inside a block. It points at that block, its *target*. See *Block references*. |
| **Task** | A block that links to one of the pages *LATER*, *TODO*, *DOING* and *DONE*, its state. See *Tasks*. |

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

- **A line that is only `-`** (blank space after it doesn't matter) counts as an empty block too. If you leave a lone `-` on a line of a block, it is saved as an empty block below, and the `-` is gone when the page is opened again.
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
- **Sections.** The page area is a stack of boxes: first the page's own blocks, then one box per linked reference. Each box is a *section*: a list of blocks. A block view has one section only.
- **Rows.** Each block is a row: its depth (0 = top level) and its text. The text may have several lines, split by line breaks. It never holds the `- `.
- **Never empty.** A section always has at least one block. An empty page is one empty block, ready to type into.
- **The cursor** is a place: which section, which block, and where in the block's text. There is one cursor for the whole page.
- **The selection** is a second point in the same block, set when you start selecting. What lies between it and the cursor is selected.

### Writing and reading
**A block is being edited only in EDIT mode, with the cursor in it.** That one block is drawn for writing. Every other block, and every block in NAV mode, is drawn for reading.

| | Being edited | Every other block |
|---|---|---|
| Block reference | as written, `((id))` | the text of its target, in the same 40 columns |
| `DONE` block | normal | dim |
| Long lines | the `focused_block` setting | the `blocks` setting |
| A line that is not wrapped | scrolls sideways with the cursor | from its start, cut with `…` |
| Selected text | marked | not marked |

A page keeps its cursor in NAV mode, so `Enter` goes on where you were, with the same selection. But the place of the cursor alone changes nothing on screen: nothing is being written there.

If the two wrap settings differ, a block can take more or fewer rows when it starts or stops being edited. The rows below it then move.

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
| `focused_block` | on | The block being edited (see *Writing and reading*) |
| `titles` | off | Page names in the box titles |
| `pages_list` | off | Page names in the pages list (right) |

- **Wrapped:** a line too long for the page continues on the next row. It is broken after the last space that fits, so words stay whole. A word longer than the whole row is broken where the row ends.
- **Not wrapped:** the text is cut at the edge and ends in `…`, so you can see there is more. This is the same for blocks, box titles and the pages list.
- **Not wrapped, the cursor's block:** instead of `…`, the line scrolls sideways so the cursor stays in view.
- Wrapping only changes the screen. The stored text is the same either way.
- **Titles:** with `titles` on, a long page name in a box title goes on to more rows.
- **Pages list:** with `pages_list` on, a long name goes on to more rows, lined up under the name, after the `# ` (see *Pages and the pages list (right)*). The journals list has only dates, which always fit.

#### How the pages list wraps without loading more
The pages list never loads the whole graph: it fetches one name per row on screen (see *What makes the lists fast*). When names wrap, those names take more rows than there are, so not all of them are drawn. The list then starts as late as needed to show the open page in full, and always starts at the beginning of a name. Clicking a row opens the name that row belongs to. `PageUp` / `PageDown` still move by as many names as the list has rows, which with wrapping can be more than one screenful.

### Typing
- A character goes in at the cursor. If text is selected, it replaces the selection.
- **`- ` at the start of a line** is the one special case. When you type a space and everything before the cursor on that line is `-` (white space before the `-` is allowed):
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
| Mouse click | Left: puts the cursor where you clicked, on a link too. Right, on a link: asks to open it (see *Opening a link*). |

- **`↑` and `↓` keep their column.** Moving through a short row and on to a long one, the cursor comes back to the column it started in. Any other key forgets that column.
- **Blocks and boxes read as one document.** The arrows cross from one block to the next, and from the last block of a box into the first block of the next box. Moving into another box saves the box you leave.
- The page scrolls by itself to keep the cursor in view. The mouse wheel scrolls 3 rows at a time.

### Selecting, copying, pasting
- **`Shift` + any arrow, `Home` or `End`** selects from where the cursor was. The selection stays inside one block: at the block's first or last row, `Shift+↑` / `Shift+↓` goes to the block's start or end, and `Shift+←` / `Shift+→` stop at the block's edges.
- Any move without `Shift` ends the selection.
- **`Ctrl-C`** copies the selection, **`Ctrl-X`** cuts it, **`Ctrl-Y`** pastes.
- **With nothing selected, `Ctrl-C` copies a reference to the block with the cursor:** `((its id))`, to paste into another block (see *Block references*). An empty block has none to copy, because it may not be stored. `Ctrl-X` does nothing then.
- **The three keys can be changed,** in `[keys]` or on the options screen, by the same rules as the undo key (see *Ctrl-Z and Cmd+Z*). A key an action gives up is free for another one.
- **Typing, `Backspace` or `Delete`** with a selection removes the selected text first. `Backspace` and `Delete` then stop: they only remove the selection.
- **This clipboard is the app's own,** kept in memory and gone when you quit or open another graph. It never goes to the system clipboard, because journal text must not leave the database without you choosing to. The one thing you can send out is a web address (see *Web links*).
- **Dragging with the mouse selects nothing.** The app takes the mouse for clicks and the wheel, so the terminal can't select text and put it on the system clipboard. Most terminals have a key that turns their own selection back on while you hold it (`Shift`, `Option` or `Fn`). The app can't prevent that.
- **The terminal's paste** (`Cmd+V` on a Mac, right-click in many terminals) also works, in EDIT mode. In a one-line field (password, rename, graph name) the first pasted line goes into the field. In NAV mode a paste does nothing, so pasted letters can't act as keys. The text arrives in one piece, so it is pasted, not typed key by key. Then `- ` lines become blocks and the line breaks stay, which typing it in could not do.

### Pasting: the rules
The same for the app's clipboard and the terminal's paste.
1. Windows line breaks (`\r\n`) become plain line breaks, and so does a `\r` on its own.
2. Lines up to the first line that starts with `- ` or is only `-` (spaces or tabs before it are allowed) go into the block at the cursor, as lines of that block.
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
- **A link opens at `[[` and closes at the first `]]`.** The name is what is between them, without the white space at its ends: `[[ abc]]` links to *abc*. The text itself is left as you typed it; nothing removes that space.
- **A page name,** wherever it comes from: not empty, no white space at its ends, no line break, no `[[` or `]]`, not starting with `[` and not ending with `]`. Length is not limited.
  - A single `[` or `]` inside is fine: `[[a]b]]`, `[[todo [x] list]]`. So is a dot at the end: `[[v1.]]`.
  - Why not at the ends: `[see [[Rust]]]` must link to *Rust*, not to *Rust]*. With this rule every allowed name reads back as itself from `[[name]]`.
  - `[[[Go]]` links to *Go*: of a run of `[`, the last two open the link.
- **What is not a link is plain text** and stays where it is: `[[]]`, `[[ ]]`, `[[x` with no `]]` after it, `[[ [abc]]`.
- **One kind of link has no `[[ ]]` or `#`:** a task state as the first word of a block, `TODO buy milk` (see *Tasks*).
- `[[ ]]` inside `` `inline code` `` or inside a ```` ``` ```` fenced code block is not a reference. It is just text. A single `` ` `` with no second one on the line is not code.
- `[[2026-12-01]]` references that day's journal, which creates it if needed. A reference can create a journal for a future date too.

### Names ignore case
`[[Rust]]`, `[[rust]]` and `#RUST` are one page, as in Logseq.

- **The first spelling written is the page's name.** If `[[Rust]]` creates the page, it is *Rust*, and a later `[[rust]]` links to *Rust*.
- **Your text keeps the case you typed.** `[[rust]]` is never changed into `[[Rust]]` while you write or save. Only a rename rewrites links (see *Rename and merge*).
- **Opening a link shows the page's own name.** Following `[[rust]]` opens *Rust*; the title, the pages list and the way back all say *Rust*.
- **How two names are compared:** by their *key*, the name in lower case. One function, `name_key` in `lv-core`, makes it, and nothing else lowercases a page name. Each character is folded by itself, so the key of `a/b` is the key of `a`, a `/`, and the key of `b`.
- **Every script that has case is folded** (Latin, Greek, Cyrillic, …). Scripts without case, such as Devanagari or Bengali, have nothing to fold.
- **Edges that stay two pages:** *Straße* and *STRASSE*; Turkish `I` and `ı`; a Greek word ending in `ς` and the same word in capitals; and a letter written two ways in Unicode (`é` as one character, or as `e` and an accent).
- Graph names are not page names: *work* and *Work* are two graphs.

### Tags: `#name`
`#Alice` is the same reference as `[[Alice]]`: it creates the page, is in the reference index, shows under linked references, opens like any link, and follows a rename. The rules for reading one:

- **It starts** with a `#` at the start of a line or after white space (a space, a tab). So `a#b` is plain text, and so is the `#` in `https://x.org/#top`.
- **It ends** at white space, at the next `#`, or at the end of the line. Punctuation at its end is not part of it: `#tag,` and `#tag.` are the tag *tag* (the characters `, . ; : ! ? ) ] }`). A dot inside stays: `#v1.2`.
- **A `#` right where a tag stopped starts the next tag:** `#a#b` is the two tags *a* and *b*. The text stays `#a#b`.
- **A name with spaces, or with a dot at its end,** is written `#[[Rust book]]`, `#[[v1.]]`.
- **Not a tag:** `# Heading` (white space after the `#`), `##`, a `#` inside code, and anything with `[` or `]` in it, such as `#[a link](…)`.
- A tag is found as soon as it is saved. If you pause while typing `#proj`, the page *proj* may exist for a moment; it goes again, silently, when the tag grows into `#project`.

This rule is our own. Logseq's may differ at the edges (which punctuation ends a tag), so an imported graph can link a few tags differently than Logseq did.

### Opening a link
A page link (`[[x]]`, `#x`, or a task word such as `TODO`) opens its page. A block reference opens its block alone, in a block view. A web link opens in your browser.

**There is one way to open a link: a box asks which one, and `Enter` goes there.** `Esc` stays. It is so for every kind of link, and also when there is only one. So a slip of the finger never takes you away from what you are writing.

| You do | What happens |
|---|---|
| Right click on a link | the box, with that link chosen |
| `Ctrl-]`, anywhere in the block | the box, with the link under the cursor chosen, otherwise the first |
| Left click on a link | places the cursor, as anywhere in the text |

- **Every link of the block is in the box,** in the order of the text, each target once.
- **A linked block shows up to 3 rows of its text,** so you can read more of it without leaving. A long web address gets up to 3 rows too.
- **When the links don't fit, the box scrolls.** The chosen one is always whole.
- **With the mouse:** a click on a row opens it, a click outside closes the box, the wheel moves the choice.
- **When there is nothing to open, the status bar says why:** the block has no link, the page or block is open already, or the block no longer exists.
- **`Ctrl-O`** goes back.

**Not every terminal passes a right click on.** Some keep it for their own menu. For those, the setting `left_click_asks` makes a left click on a link open the box as well.

### Web links
- **What counts:** `http://` or `https://`, up to a space or another link. Punctuation at the end belongs to the sentence, and so does a closing bracket that was not opened in the address. So `[label](https://x.org).` works, and so does `https://x.org/a_(b)`.
- **Not in code,** and not inside `[[ ]]`.
- **On screen** it stays as written.
- **It is not in the reference index.** It doesn't point at anything in the graph.
- **The address leaves log-vault** when you open it: the browser gets it, and may keep it in its history. Nothing else is sent, and nothing before you choose it in the box. The system's own command opens it: `open` on a Mac, `xdg-open` on Linux.

### Block references
`((6b15846e-7042-4fae-a3b3-ab01d6725f89))` in a block points at the block with that id, as in Logseq.

- **What counts:** `((`, the id's 36 characters (upper or lower case), `))`, and nothing else inside. Anything else in `(( ))` is plain text.
- **Not in code,** as for page links. `[[((…))]]` is a link to a page with that name.
- **On screen** it is shown as the first line of its target, underlined. Your text isn't changed: only the drawing differs.
  - It always takes the 40 columns of `((id))`. A shorter line is centred in them, a longer one is cut with `…`. So the rows of a block are the same when you write in it and when you read it, and nothing moves. To read more, open the box of links.
  - In the block being edited it is shown as written (see *Writing and reading*).
  - Only one level is filled in. A reference inside the shown text stays as written, so two blocks that point at each other can't loop.
  - An edited target shows its new text after the save.
  - In the dim rows above a linked reference it is filled in too.
- **To open the target,** see *Opening a link*. All 40 columns are the link, also where the text shown has a page link in it.
- **To write one,** type `((` and a few words of the block (see *Suggestions while typing a link*). Or copy it from its target: `Ctrl-C` with nothing selected, then `Ctrl-Y` where you want it.
- **The target may not exist:** it was deleted, or it was never in the export. The reference is then shown as written, dim, and works again if the block comes back. The same for a target with no text.
- **A reference doesn't keep its target alive,** and doesn't keep any page alive.
- **A page rename never touches it.** It holds an id, not a name.

### The reference index
Every block's references are also stored in a separate table: one row per (block, page it references). Block references have a table of the same kind: one row per (block, id it points at). Both are updated in the same write as the block itself, only for blocks whose text changed.

This is what makes everything else fast. "Which blocks mention *Alice*?" is one lookup in the index, not a scan of every block in the graph. Linked references, rename and page clean-up all use it.

The index is a copy of what the text says, so it can drift if there is a bug. Debug builds re-read every block after every write and check that the index matches exactly (see *Integrity*).

---

## Graphs

A graph is a named set of pages inside the one database. Use them to keep things apart: *Personal*, *Work*.

- **Graphs share nothing.** A page, a reference, a linked reference, a search and a link suggestion all belong to one graph. `[[Alice]]` in *Work* and `[[Alice]]` in *Personal* are two pages. The integrity check verifies that nothing crosses graphs.
- **One password for all of them.** Graphs are not separate files and have no password of their own: unlocking the database unlocks every graph.
- **Names:** not empty, spaces around them are dropped, and no two graphs have the same name. Case counts: *work* and *Work* are two graphs. There are no other limits.
- **The first graph** is made with the database: the create form asks for its name. More are made with *+ New graph* in the graphs list (`g` in NAV mode).
- **Which graph opens:** the one you used last. That is stored inside the database (table `meta`), not in a file beside it, so nothing outside the encrypted file says which graphs you have or use.
- **Switching** saves the open page and leaves it (an empty page is removed, as when you leave any page), then opens the other graph on today's journal. What the editor remembered about pages (cursor, undo) is kept per graph and page until the app quits.
- **Renaming** (`r` in the graphs list) changes only the name. Pages, references and the search index hang on the graph's number, so nothing else is written, however large the graph is.
- **Import** makes a new graph, or fills the first graph of a database that is just being created. It never writes into a graph that has pages (see *Import*).
- **Not there yet:** deleting a graph, moving or linking pages between graphs, searching all graphs at once.

---

## Journals

- A journal is simply a page named by a date, written exactly `YYYY-MM-DD`: 10 characters, with the zeros, and a real day. `2026-01-06` is a journal; `2026-1-6` and `2026-02-30` are ordinary pages. `is_journal` is stored with the page so lists can filter on it, but it always follows from the name.
- **Today's journal opens on start.** It is today when the app started; it does not roll over at midnight.
- **An empty day is not stored.** Opening a day creates nothing. The page row is written only when you type something into it (or a reference names it). Walk back through a hundred empty days and the database doesn't change.
- **Journals can't be renamed,** and no page can be renamed to a date. A date name always means "that day". Renaming a page to the name it already has is refused too (`That is the current name`).

### The journals list (left)
The list has **one row per day**, newest at the top, going back without end. It is not a list of stored journals: each row is computed from the date (top row minus row number), so building it costs nothing, however far back you scroll.

- **The top row is today.** Days after today are not listed, written or not. A journal for a later date (e.g. created by `[[2027-01-01]]`) is reached through its reference, and listing it would put a row for every empty day up to it.
- **The column is as wide as a date** (14 columns with its border) and stays that wide. The *Page width* setting only shares the rest between the page and the pages list.
- Days with something written are drawn normally; empty days are dim.
- To know which days in view are written, the app asks the database for the stored journals **between the first and last date on screen** — one small query. Dates in `YYYY-MM-DD` sort the same way as text, so this is a plain range lookup on the page-name index.
- Writing on a past day: go to it with the arrows, press `Enter`, type. It is stored on the first save.

---

## Pages and the pages list (right)

- Above it is the box with the task states (see *Tasks*).
- The right list holds every page that is not a journal, A→Z.
- Each name starts with a drawn `# `, like the `- ` of a block. When a long name wraps, its other rows line up under the name, after the `# `, so every name visibly starts at the left.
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

- Each one is shown with the blocks under it, under the name of the page it lives in.
- **The blocks above it are shown too,** so you see what it was written under: one dim row each, outermost first, between the title and the block.
  ```
  ┌ 2026-12-24 ──────────────────────────────┐
  │ India has many [[National Park]]s        │ dim
  │   MP has a few of them too.              │ dim
  │     - People can spot [[Tiger]] in those │ the linked block
  └──────────────────────────────────────────┘
  ```
  - A row above has no `- ` and is indented as on its page. It shows the first line of its block, cut with `…` when the line is too long or the block has more lines.
  - It can't be edited here, and the cursor never enters it: the arrows step over it.
  - The linked block is drawn one level deeper for each row above it.
  - A click on it opens that block alone (see *Block view*). A right click on a link in it asks to open the link.
  - They come from the blocks of the source page, which are loaded anyway to show the linked block.
- Two linked blocks of one page are two boxes. A block above both is drawn in both.
- A click on a box's title opens the page it lives in, with the cursor in the linked block.
- Journals come first, newest first; then other pages, A→Z.
- If a block and one of its children both reference the page, only the outer one is listed. The child is already inside it.
- Blocks of the page itself are not listed.

### Each one is its own editor
The page area is a stack of separate editors, each in its own box: the page's own text first, then one box per linked reference. When you edit a linked reference, **the change goes into the original block**, e.g. in the journal where you wrote it. Nothing is copied into this page.

How the app knows which block to write: when the page loads, the database worker gives each linked reference a key and remembers which block that key stands for. Saving the box sends the key and its blocks, each with its id; the worker replaces just that block and its children. The other blocks of that journal are not rewritten.

- A linked reference stays on screen while you are on the page, even if you edit the `[[reference]]` out of it.
- Emptying a linked reference deletes the block from its source page, but only when you leave the page. Until then the empty box stays, so you can retype it or undo.
- The delete happens in the save just before leaving. If the leaving then doesn't happen (there was no page to go to, a rename was refused, the quit save failed), the block is already deleted, so its empty box is taken off the page. The page's undo steps are dropped with it.

---

## Block view

Any block can be opened alone: the page area then shows that block and the blocks under it, and nothing else of its page. This is Logseq's zoom.

```
┌ 2026-12-24 ──────────────────────────────┐
│ India has many [[National Park]]s        │ dim: the block above
│   - MP has a few of them too.            │ the open block
│     - People can spot [[Tiger]] in those │
│     - Kanha is the best known.           │
└──────────────────────────────────────────┘
```

- **It is a linked reference shown alone.** The box has the page's name as its title, the blocks above as dim rows, and the block with everything under it to edit. It is drawn, edited and saved as a linked reference is: a save rewrites that block and the blocks under it, on its page. There is no second way to show or store a block.
- **The open page is the page the block is on.** The lists mark that page, and rename works on it. There is no *Hierarchy* list and there are no linked references.
- **Ways in:** `Ctrl-B` in EDIT, for the block with the cursor (in the page's own text or in a linked reference); a click on a block's `- `; a click on a row above a linked reference; opening a block reference.
- **Ways out:**
  - `u` in NAV goes one level out: the block view of the parent. From a top-level block it opens the whole page, with the cursor in that block.
  - A click on a row above opens that block. A click on the title opens the whole page.
  - `Ctrl-O` goes back to where the first block view was opened from. Going from one block view to another adds nothing to the way back. If you are on that page already (after `u`, or a click on the title), it goes to the page before it.
- **An empty block can't be opened.**
- **Emptying the open block** deletes it from its page when you leave, as for a linked reference. If the leaving then doesn't happen, the whole page opens instead: there is nothing left to show.
- **Nothing is remembered** about a block view after leaving it: no cursor, no undo steps.

How the block is found: by its id, which its row carries (see *Block identity*). The page is saved first, so what you see is what opens.

Limits:
- After leaving a block view by a link, `Ctrl-O` leads back to the whole page, not to the block view. The way back holds page names only.

---

## Hierarchy

A `/` in a page name puts the page under another, as Logseq's namespaces do: *Projects/log-vault* is under *Projects*.

- **A hierarchy name** has a `/`, and every part between the `/`s is not empty and has no white space at its ends: `a/b/c`. In any other name (`a / b`, `a//b`, `/a`, `a/`) the `/` is a plain character and the page is under nothing. `parent` in `lv-core` owns this rule.
- **The parent** of `a/b/c` is `a/b`, whose parent is `a`. Case is ignored, as for every name: *Projects/X* is under *projects*.
- **Parents are not stored for being parents.** A link to `a/b/c` creates the page `a/b/c` only. `a` and `a/b` are pages only if they have text or a link, like every page. The hierarchy needs no stored parents: it is read from the names.
- **A page with pages under it shows a *Hierarchy* list,** after its own blocks and before the linked references: every page under it, as a tree, A→Z whatever the case. A part on the way that has no page of its own (`b`, when only `a/b/c` is stored) is a row too, and opens like any page: empty, with its own list.
- **The list is read-only.** In NAV, `↑`/`↓` walk through it between the page's box and the linked references, and `Enter` opens the selected row. A click opens a row.
- **A page under another shows the way up in its title:** `a / b / c`. A click on `a` or `b` opens that parent. In NAV, `u` opens the parent.
- **The pages list stays flat.** It is sorted by key, so a parent's pages come soon after it.

How the pages under one are found, with no table of their own: every key that starts with the parent's key and a `/` lies in one range of the name index, from `key/` up to (not including) `key0`, since `0` is the character right after `/`. One range read finds them, however many pages the graph has. `is_under` in `lv-core` then drops names that are in the range but not in the hierarchy (`a/ b`), so the rule stays in one place.

---

## Tasks

A block is a task when it links to a state: one of the pages *LATER*, *TODO*, *DOING* and *DONE*. There is no other kind of data behind it. `lv-core` owns the states and all the rules here.

- **Written as in Logseq,** a state is the first word of the block: `TODO buy milk`. It must be at the very start, in capitals, and followed by white space or nothing. So `Todo buy milk`, `TODO: buy milk` and `buy milk TODO` are plain text, and so is `## TODO x`.
- **Written as a link,** it can be anywhere in the block and in any case: `buy milk #todo`, `[[TODO]]`, `#[[TODO]]`.
- **All forms are the same link.** The plain word is found by the same function as every other link, so it is in the reference index, creates the page, shows under its linked references, and opens like any link.
- **A block with two states** is on both pages and in both counts. Its own state is the first one in the text.
- Not everything you write is meant as a task: a block that begins `DONE deal` is one too. Logseq does the same.

### The task key
`Ctrl-T` moves the block with the cursor on: no state → TODO → DOING → DONE → no state. LATER goes to DOING, like TODO; the key never writes LATER.

- A block with no state gets the plain word: `TODO buy milk`. A state that is there is changed in place and keeps its form: `#todo` becomes `#DOING`.
- After DONE the state is taken out with the one space after it, so four presses give back the text you began with. Two words or two lines never join.
- A block that starts with a code fence gets `TODO` on a line of its own. On the line of the fence it would break the fence.
- The cursor stays on its character. One press is one undo step.
- `Cmd+Enter`, Logseq's key, does the same where the terminal sends it (see *Ctrl-Z and Cmd+Z*).

### The Tasks box
Above the pages list: the four states, always all four, each with the number of blocks in the graph that link to it. Each number is one count in the reference index, and they are refreshed together with the lists. Nothing is ever taken off the DONE count by itself.

- In NAV, `↑` from the first page of the list goes into the box, and `↓` from DONE goes to the first page. As in the pages list, a row opens as you move to it.
- A state with tasks is also in the pages list. Only one of the two lists has the pointer `▶`: the Tasks box while it has the focus, otherwise the pages list.
- The box needs 6 rows and leaves the pages list at least 5. On a shorter screen it is not shown.
- A DONE block is drawn dim, except while it is being edited (see *Writing and reading*).

**A state's page can't be renamed** (`A task state can't be renamed`), not even its case: the plain word `TODO` is always the page *TODO*, so no other name would fit it. Another page can be renamed to *TODO*: it merges, and its links become tasks. If the first link ever written was `#todo`, the page is named *todo*. The box still says TODO.

**Turned off** (`[tasks] enabled = false`), the box, the dimming and the key are gone. The words are still links and the pages are still there, because the setting is about the screen, and the reference index must not depend on it.

---

## Rename and merge

- Renaming *Alice* to *Alicia* rewrites every link to *Alice* (`[[Alice]]` to `[[Alicia]]`) everywhere in the graph. It finds those blocks through the reference index, so only blocks that really mention *Alice* are read and written.
- **Each reference keeps the form it was written in:** `#Alice` becomes `#Alicia`. If the new name can't be a plain tag (it has a space, or ends in punctuation), the tag becomes `#[[Alicia Smith]]`.
- **Every link to the page is rewritten, whatever its case:** `[[alice]]` and `#ALICE` become the new name too. References inside code are left alone.
- **A rename may change only the case** (*Rust* to *rust*). That is a rename, never a merge, and it rewrites the links like any other.
- **The pages under it are renamed with it:** *a* to *z* also makes *a/b* into *z/b* and *a/b/c* into *z/b/c*, and rewrites every link to them. Only the start of each name changes; the rest stays as written. A parent with no page of its own can be renamed too: its pages move.
- **Refused: a name its pages could not sit under.** Renaming *a* to `x/` would make *a/b* into `x//b`, which is under nothing (`Pages under it can't keep that name`). A page with nothing under it can take such a name.
- **If *Alicia* already exists, the pages are merged** after you confirm: *Alice*'s blocks move to the end of *Alicia*, keeping their identity, all references point to *Alicia*, and *Alice* is deleted. *Alicia* keeps its spelling. When pages under it land on existing pages too, you are asked once for all of them (`"z/b" and 2 more already exist`), and each pair is merged.
- **Refused: a task state** (see *Tasks*).
- **The way back and the recent pages follow the rename:** `Ctrl-O` opens the page under its new name.
- All of it is one transaction: you never see half a rename.

---

## Saving

- **Automatic.** About 0.8 seconds after you stop typing, and also when you change page, enter NAV, follow a link, or quit.
- **In the background.** Saves run on a separate worker thread, one after another, in order. You can keep typing while a save runs; the next save compares against the finished one.
- **Only what changed is written:**
  1. The page's blocks are sent to the database worker, each with its id.
  2. Each is compared with the stored block that has the same id (see *Block identity*).
  3. Unchanged blocks are not touched at all. Changed ones are updated; new ones inserted; missing ones deleted.
  4. The reference index is updated only for blocks whose text changed.
  5. Only pages that lost a reference are checked for removal.
- **If a save fails** (the disk is full, say), the status bar says `Couldn't save: …` and the text counts as unsaved again: the next save tries it again. Until it is saved you stay on the page: links, lists, `Ctrl-O`, graphs and renames don't leave it, since the text is only on the screen. The one exception is a linked reference whose block no longer exists: there is nowhere to save it, so it holds nothing back.
- **Quit saves first.** If that save fails, the app stays open and says why; `Ctrl-Q` again quits without saving.
- **Empty blocks at the end of a page are not stored.** They are only a place to type.

Known gap: if you type without ever pausing, nothing is saved until you pause, press `Esc`, change box or page, or quit.

### Block identity
Every block has an id: a UUID, such as `6b15846e-7042-4fae-a3b3-ab01d6725f89`. It never changes. Block references point at it, and it is how a save knows which block is which.

- **A block has its id from the moment its row is on screen.** New ones are random. Imported blocks keep the one Logseq gave them.
- **A save sends every block with its id.** The database finds the stored block with that id. Nothing is guessed from the text, so a block can be edited, moved and have new blocks around it, all in one save, and it is still the same block.

| You do | The id |
|---|---|
| Type, `Tab`, `Shift+Tab` | stays |
| `Enter`, a typed `- ` on a later line | the old block keeps its own, the new block gets a new one |
| Join two blocks | the upper one keeps its own, the lower one's is gone |
| Undo, redo | every block has the id it had, even if its deletion was already saved |
| Paste | new ids. Pasted into an empty block, the first pasted block keeps the id of that empty block |
| Rename or merge pages | stays |

- **No two blocks of a graph have one id.** Two graphs may: one export can be imported twice.
- **Known edge:** a line starting with `- ` can come to be inside a block without being typed as such (you delete the characters before it). It is stored as a block of its own, and that block gets a new id at each save until the page is opened again.
- **Copying a block's text makes a new block.** There is no way to move a block to another page with its id.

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

- **`Ctrl-Z` / `Ctrl-R`: the keys that are set.** Ctrl keys reach the app in every terminal. They can be changed, in `[keys]` or on the options screen, to Ctrl, Alt or Cmd with a letter or `]`. `Ctrl-Shift-Z` is not offered for redo, because most terminals send the same thing for it as for `Ctrl-Z`. Shift is allowed with Cmd only: a terminal that sends Cmd keys also says whether Shift was down.
- **`Cmd+Z` / `Cmd+Shift+Z`: always on.** They are checked after the keys that are set, so they never get in the way, and on a Mac they are what your hands expect.

**When Cmd reaches the app.** At start the app asks the terminal for the newer key reports (the same ones that tell `Shift+Enter` from `Enter`). A terminal that has them can report Cmd like any other modifier, but many keep Cmd keys for themselves: tried on a Mac, neither Alacritty nor macOS Terminal passed `Cmd+Z` on. There, use the Ctrl keys, or tell the terminal to send Ctrl-Z for `Cmd+Z` (see the manual). Cmd keys stay available, as built-in keys and as keys you can set, for terminals that do send them. That is also why the set keys stay Ctrl by default: with Cmd as the default, undo would not work at all in those terminals.

### Where the cursor starts
- A page you have visited since starting the app: where you left it.
- A journal, first visit: in a new empty block at its end, ready to write. The same when what was remembered about it was dropped because it changed from elsewhere.
- Any other page, first visit: its first block.

---

## Settings

Settings are in `config.toml` (see the manual), and every one can be changed on the options screen (`o` in NAV mode); for colours, the screen offers the named ones, and a `#rrggbb` colour is set in the file. A change applies at once and is written to the file at once.

**Your file stays yours.** Only the value that changed is touched. Comments, blank lines, order and spacing stay byte for byte, whichever way the setting was written (`[wrap]` + `blocks = true`, `wrap.blocks = true`, or `wrap = { blocks = true }`). This is why the `toml_edit` crate is used for writing: it reads the file in a form that remembers all of that. The file is written only if the app accepts the result. So a file with a mistake in it is left alone, whether it can't be read as TOML or holds a setting the app doesn't accept. The change then applies until you quit, and the status bar says the file has a mistake. The same happens, with the reason, if the file can't be written. The one exception is a change that corrects the mistake: if the page width in the file is 5, which is not allowed, a new page width from the options screen takes its place and is written.

The config file holds settings only, never journal text, so it is a plain file outside the database.

---

## The database, and why it is built this way

### One encrypted file
Logseq keeps one Markdown file per page. Each file name, size and modified time is visible to the operating system, backups, and search indexes, even if the contents were encrypted: they show which days you wrote on and how much.

log-vault keeps **everything in one SQLCipher file**. SQLCipher encrypts the whole database file: text, page names, dates, the index, everything. Outside the file, only its total size and last change are visible.

- The password is never stored. A wrong password simply fails to decrypt the file; the app can't tell it apart from a file that isn't a log-vault database, and says so.
- The file is created readable only by you (`0600`), in a folder only you can open (`0700`). That holds for the default folder, which the app makes; a folder you name yourself (`log-vault <path>`) is left as it is.
- SQLite's temporary data is kept in memory, not in temp files. The short-lived rollback file SQLite writes next to the database during a write is encrypted too.
- Our copies of the password are wiped from memory after use. Password fields are our own small input, not the text editor, because the text editor keeps undo copies.
- There is no state file outside the database. Even "which graph did I use last" is stored inside it.

### The tables
```
graph      id, name (unique)
page       id, graph, name, name_key, is_journal  name_key unique per graph
block      id, uuid, page, parent, position, content, edited
block_ref  block, page                          the reference index: links to pages
block_link block, target uuid                   the reference index: links to blocks
meta       key, value                           "this is log-vault", schema version, last graph
block_text the search index over block.content  (FTS5)
```

`name` is the page's name as shown. `name_key` is the same name in lower case (see *Names ignore case*); it is what makes two spellings one page, and what the lists are sorted by. It is made in Rust, not in SQL: SQLite's own `lower()` and `NOCASE` know only English letters.

A block has two numbers. `id` is the number of its row and is used inside the database only: the other tables and the search index point at it. `uuid` is the block's id everywhere else (see *Block identity*). It is stored as 16 bytes and has an index, so a block is found by it in one lookup.

`edited` is when the text of the block was last written in log-vault, in seconds. It is empty for an imported block until you edit it. It is used for one thing: *Heat*. It has an index that holds only the blocks with a time.

`block_link` holds the id as written in the text, not a row number. So a reference to a block that doesn't exist can be stored too, and is right again when undo brings the block back.

The schema version is 5. It changes when the tables do, and when what counts as a link does: the reference index of an older file would not match its text. There is no upgrade from another version: such a database is refused when it opens (`This database was made by an older log-vault…`) and is not changed.

### The search index
`block_text` is an SQLite FTS5 table over the text of every block. It is what makes text search fast (see *Search*).

- **Inside the encrypted file,** like everything else. It keeps no second copy of the text: it points at the `block` rows.
- **It can't fall behind.** Triggers on `block` update it inside the same transaction as every insert, edit and delete, so a save, an import or a rename changes text and index together or not at all.
- **`trigram`:** the index stores every 3 characters in a row. That finds any part of a word (`ffee` finds `coffee`), in any language, whatever the case. The price: a search needs at least 3 characters, and the index is roughly as large as the text.
- It is created with the database. There is no code that adds it to a database made before it existed: nothing has been released, so such a database is created again.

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
Row numbers count up and are never handed out again, so an old one can never land on a newer row. A block's UUID is random, and only ever comes back with the block itself: undoing its deletion gives it a new row number and its old UUID.

### Why the reference index is a table
Without it, every linked-reference view, rename and page clean-up would re-read every block of the graph. With it, each is a lookup. The cost is keeping it exact, which the integrity check guards.

### What makes the lists fast
`page` has a unique index on (graph, name_key). It serves every lookup of a page by name and every list query: the journal date range, the A→Z window of pages, "how many pages come before this one", and the pages under a page (see *Hierarchy*). The app never loads all pages at once.

Current limit: a page's linked references are all loaded when the page opens. A page referenced from thousands of blocks loads them all.

---

## Integrity: the rules that must always hold

1. A page exists only while it has non-empty text or a reference (the open page waits until you leave it).
2. The reference index, to pages and to blocks, equals what re-reading every block's text gives.
3. No orphans: every block is in an existing page, its parent is in the same page, every reference points at an existing block and page, and nothing crosses graphs.
4. Trees are sound: no cycles, and sibling positions are unique.
5. Every write is one transaction. A crash leaves the old state or the new state, never half.
6. Every stored page name is valid (see *References: how pages come to exist*), its key is the key of that name, and the journal flag follows the name: set for a date name, and only for one.
7. Every name a block references has a page, found by key.
8. No two blocks of a graph have the same UUID.

How this is checked:
- An integrity check re-reads the whole graph from scratch and verifies rules 1–4 and 6–8.
- Debug builds run it after **every** write and stop at once if a rule is broken.
- Tests run hundreds of random sequences of edits, renames, merges and reference changes, checking after each step.
- Another test types, joins, pastes and undoes at random in the real app, and compares every block and its id on screen with the database after each save.

---

## Import: bringing a Logseq graph in

`log-vault --import <file.edn>` reads a Logseq export into a **new graph**. Only Logseq's file-graph *Export graph → EDN* is read (a file that starts `{:version 1 :blocks …}`). More formats can be added later: each one only needs a reader.

### Three steps, three crates
```
file text ──lv-edn──▶ EDN value ──lv-import──▶ pages (name + blocks) ──lv-store──▶ new graph
```
- **`lv-edn`** reads EDN, the data format Logseq exports. It is our own reader with no dependencies. It keeps `#uuid "…"` and `#inst "…"` as written without checking them, so a broken one can't make an import fail. Nesting is limited to 1,024 levels, and the reader is a loop, not recursion, so a hostile file gives an error, not a crash.
- **`lv-import`** turns Logseq's shape into the *common shape*: a list of pages, each a name and blocks, exactly as the editor would store them. It is pure: text in, pages out.
- **`lv-store`** writes the common shape. It knows nothing about Logseq.

### What becomes what
| In Logseq | In log-vault | Why |
|---|---|---|
| Journal `Dec 6th, 2026` (or any Logseq date format) | Journal `2026-12-06` | Journals here are always named by the date. |
| `[[Dec 5th, 2026]]` | `[[2026-12-05]]` | References follow the page. |
| Pages `Rust` and `rust`, `[[RUST]]` | One page, named as first written in the file; every reference rewritten to it | Names ignore case in both. The rewrite makes the spelling the same everywhere. |
| Pages `Notes` and `notes` | One page: the first one's blocks, then the second's | Same reason. |
| A block's properties, exported as `{:owner #{"Rishav"} :year "2026"}` | Lines `owner:: [[Rishav]]` and `year:: 2026` at the end of the block | Logseq exports properties apart from the text. They are written back as text so nothing is lost. Values exported as a set were page references in Logseq, so they are here too. Logseq's own `id` and `collapsed` are left out. |
| Page properties | A first block holding those lines | |
| `#tag`, `#[[multi word]]` | The same text, and a link | Tags are links here too, so they follow the renames above: `#RUST` becomes `#rust` when `rust` was written first, and `#[[Dec 4th, 2026]]` becomes `#[[2026-12-04]]`. Each keeps its form. |
| `TODO`, `LATER`, `DOING`, `DONE` at the start of a block | The same text, and a task | Both apps write a state this way (see *Tasks*). |
| `NOW` at the start of a block | `DOING` | It is Logseq's other word for the same state. |
| A block's id, `:block/id` | The same id | Block references point at it. If a file has one id twice, the first block keeps it. A block whose id is missing or broken gets a new one. |
| `((block id))` | The same text, and a block reference | See *Block references*. A reference to an empty block that was dropped points at nothing. |
| `WAITING`, `CANCELED`, `SCHEDULED:` | The same text | log-vault doesn't understand these yet. Kept as text, nothing is lost. |
| Empty blocks without children | Dropped | Logseq leaves many behind. |
| Page name that is not allowed here (`[[`, `]]`, `[` first, `]` last), also inside a property value | Its `[` `]` become `(` `)`; a line break becomes a space | A name that is allowed, such as `a]b`, is kept as written. |
| A page referenced but never written | Exists while something references it | The normal page rule. |

`[[…]]` inside code is never touched, as everywhere else.

### How journals are found
The export doesn't say which date format Logseq was set to. So every name (pages and references) is tried against each of Logseq's 27 journal title formats. A name matches a format only if it is a real date **and** printing that date in the format gives the name back, so `Dec 6th` (no year) or `Mon, 06-12-2026` (it was a Sunday) are not journals.

The **one** format with the most matching names wins, and only names in that format become journals. One format per file, because `03-04-2026` could be March 4 or April 3: if the file also has `13-04-2026`, it must be day-month. A tie goes to the format Logseq itself tries first. Names already in `YYYY-MM-DD` are journals anyway.

Month and day names are English only; journals titled in another language import as normal pages.

### Why imported text goes through the editor's format
Logseq allows a block's text to contain a line starting with `- `. In log-vault's text form that line starts a new block. If the import stored Logseq's blocks as they are, such a block would silently split the first time you edited the page. So each page is turned into text and parsed back before it is stored. What is stored is exactly what the editor would store, and **opening and saving an imported page changes nothing**.

### Why a new graph, in one transaction
- Import never writes into a graph that has pages, so it can't damage anything.
- **You name the graph.** The unlock form has a *Graph* field, filled in with the file's name as a start.
  - Into an existing database, the import makes a new graph with that name. A name in use is refused on the form, before anything is written, so importing twice can't happen by accident.
  - With no database yet, the form is the create form, which already asks for the first graph's name. The import fills that first graph. There is no second, empty graph beside it.
- With no database yet, the export is read *before* the database is created. A file that can't be imported creates nothing.
- The whole import is one transaction, like every write. If anything fails, the database is exactly as before.
- The export file is plaintext on disk before we ever see it. The import reads it and writes nothing else outside the database. Delete the export file afterwards.

DB-graph exports (the newer, database-based Logseq) have another shape and are refused with a message.

---

## Search

`f` in NAV mode opens one screen for two searches in the open graph: page names and block text. How to use it: `docs/manual.md`, *Search*.

### What is searched, and how
- **Page names** are matched without an index: there are far fewer names than blocks. A name matches if it contains every word you typed, anywhere in it and in any order, whatever the case: `amazon orders` finds *Orders from amazon*. Order: the name itself, names that start with what you typed, names that hold it as typed, the rest; shorter first.
- **Journals** have no words in their name, so their date is turned into words when searching: `2026-11-03` also answers to `november`, `nov`, `tuesday`, `3`, `3rd` and `2026-11`. Every word typed must fit one of these (a word fits if the date, month or weekday starts with it, or it is the day's number). Nothing is stored for this. Only journals with text are found.
- **Block text** goes through the search index. Every word of 3 or more characters is looked up there; shorter words then narrow what was found, by plain comparison. A query with no word that long can't use the index, so it searches page names only.
- **The index is always read first,** then only the blocks it found. The query fixes that order, because SQLite on its own went through every block of the graph and asked the index about each one: 18 seconds instead of 1 ms in a graph of 55,000 blocks.
- What you type is never read as search syntax: each word is quoted before it reaches the index.
- **Order of text results:** blocks holding the words as typed, side by side, first; then by the index's own ranking; a tie goes to journals, newest first.

### Results a few at a time
3 pages and 5 text results are shown. The backend looks up one more than asked for, only to know whether a `↓ more` row is needed. `Enter` on that row asks again for a longer list; the choice moves to the first new result.

### Typing never waits
Each query goes to the database worker with a number. When an answer comes back with an older number than the newest query, it is dropped. So a slow answer for `cof` can never replace the results for `coffee`.

### How a text result is shown
The page name on one row (cut with `…`, never wrapped), then up to 3 rows of the block. A longer block is cut so the row with the **first match** is among them, with `…` where text was left out. Line breaks inside the block are shown as spaces.

### The box in the margin
Every result starts 6 columns in. That margin is empty except beside the chosen result, where a narrow box as tall as the result holds a `▶`. The box is drawn in the margin, not around the text, so nothing moves when the choice moves.

### Opening a text result
The page opens and the cursor goes to that block, at the first match, in EDIT mode. If the block was deleted in between, the page opens as usual.

## Suggestions while typing a link

After each key that changes text, the editor asks for the link being typed at the cursor. The answer comes from the same code that finds links (`typed_link` beside `ref_spans` in `lv-core`), so suggestions open exactly where a link can be:
- a `[[` with no `]]` between it and the cursor is a link being typed (`#[[` is a tag in that form); of two, the inner one;
- otherwise a `#` that starts a tag, with the cursor right at the end of its name, is a tag being typed. After `#tag.` or `#tag ` the tag has ended and nothing is suggested. After `#a#` the second tag is;
- a `((` with no `))` between it and the cursor is a block reference being typed; of two, the inner one. In an open `[[` it is part of the page name, and right after a `#name` part of the tag. A `[[` in it is typed first, and a `#` in it is one of the words;
- inside a fenced code block or closed inline code, nothing is. After a single `` ` `` links work, so suggestions do too.

**Pages.** For `[[` and `#`, the name so far is sent to the database worker (numbered, like search queries) and up to 6 matching page names come back, pages first, then journals. With no name yet, the list is the pages opened last in this session, which needs no lookup.

**Blocks.** For `((`, up to 6 blocks that have every word typed after it, in any order. Each row is the first line of the block and, dim, its page.

| Typed after `((` | Searched | Order |
|---|---|---|
| a word of 3 or more characters | every block, through the search index (see *What is searched, and how*) | best match first |
| nothing, or only shorter words | only hot blocks | hottest first |

- In the second case a dim last row says `Type 3 letters to search all blocks`. If no hot block fits, that row is all there is: `Enter` makes a new block as always, and `Esc` closes the box.
- The block you are typing in is not offered.
- When every block was searched and none fits, there is no list, so `Enter` makes a new block as always. `((` is also plain text, and must not get in the way.
- The chosen block shows its text at once. It doesn't wait for the save.

### Heat: which blocks come first
The search index can't look up 1 or 2 characters, and reading every block at every key would be slow in a large graph. So without a longer word only **hot** blocks are offered.

**Heat = links + freshness.** Links: how many blocks point at the block, from the reference index. A block that points at it twice counts once. If the same export was imported into two graphs, the links in both count; the blocks offered are always from the open graph. Freshness: how long ago its text was last edited:

| Last edited | Freshness |
|---|---|
| within 1 day | 3 |
| within 7 days | 2 |
| within 30 days | 1 |
| longer ago, or never | 0 |

- **They are added, not multiplied.** So a block you link to all the time stays hot, however old it is, and freshness lifts what you work on now.
- **The same heat:** the block edited last comes first, then the one made last.
- **No heat, no offer.** The text of an import was not edited here, so in a graph that was just imported only blocks that others point at are hot.
- **An edit** is new text in log-vault. Moving a block and renaming a page are not.
- **It limits the search.** Only the 500 most linked blocks and the 500 edited last are compared with what you typed, each found through an index. In a graph of 55,000 blocks with 10,000 references that takes about 7 ms.

### Choosing a suggestion
- `Enter` or `Tab` replaces what was typed of the link, from its `[[`, `#` or `((` to the cursor, with the whole link. A `]]` or `))` right after the cursor is replaced too. This is one undo step.
- A tag is written `#name` only if that reads back as the same name; otherwise `#[[name]]`.
- `+ New page` keeps what you typed. A link written this way creates its page on save, as any typed link does, unless a page with that name in another case exists; then it links to that page.
- Any key that is not typing or deleting (a cursor move, a click, `Esc`) closes the list.

## EDIT and NAV

- **EDIT:** typing goes into the block with the cursor.
- **NAV:** `Esc` from EDIT. The screen is three columns: journals, the page, pages. `←` `→` choose a column, `↑` `↓` move in it: day to day, box to box, page to page, and above the first page the task states. `Enter` or `Esc` goes back to writing. `f` opens search, `o` the options. `u` goes up: to the parent page, or in a block view one level out.

`Esc` is the only mode key. Key details are in `docs/manual.md`.
