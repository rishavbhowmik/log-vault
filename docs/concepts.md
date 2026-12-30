# Concepts

How log-vault works and why. This is the lasting reference. The development log (the `specs` folder next to this file) is temporary.

## The words

| Word | Meaning |
|---|---|
| **Database** | One encrypted file, one password. Holds every graph. |
| **Graph** | A named collection of pages. Graphs never share pages or references. See *Graphs*. |
| **Page** | A named document made of blocks. Names ignore case (see *Names ignore case*). A `/` in a name can put the page under another (see *Hierarchy*). |
| **Journal** | A page whose name is a date, `YYYY-MM-DD`. One per day. Can't be renamed. |
| **Block** | One entry of a page: a `- ` bullet, its extra lines, and its child blocks. |
| **Parent**, **children** | The block one level above a block, and the blocks one level under it. For page names, *parent* is the page a page is under. |
| **The blocks above it**, **the blocks under it** | The parent, its parent, and so on to the top level. The children, their children, and so on. |
| **Block view** | The page area showing one block alone, with the blocks under it. See *Block view*. |
| **Reference** | `[[Page name]]` or `#name` inside a block. It links that block to the page. |
| **Tag** | A reference written as `#name`. Nothing else is different about it. |
| **Block id** | A UUID that belongs to one block for as long as the block exists. See *Block identity*. |
| **Block reference** | `((block id))` inside a block. It points at that block, its *target*. See *Block references*. |
| **Task** | A block that links to one of the pages *LATER*, *TODO*, *DOING* and *DONE*, its state. See *Tasks*. |

---

## Blocks: how you write them

A page is a tree of blocks, one database row each. The `- ` in front of a block is never stored.

| You press | What happens |
|---|---|
| `Enter` | The block breaks in two at the cursor. The text after the cursor goes to a new block on the row right below: the first child if the block has children, otherwise the next sibling. (A sibling there would take the children over.) At the end of the text the new block is empty. At the start, a new empty block goes above. In a nested block that is still empty, the block goes one level up instead. |
| `Backspace` at the start of a block | It joins the block above. Its children stay. |

(`Shift+Enter`, `Tab` / `Shift+Tab` and `Delete` at the end of a block: the manual, *Writing (EDIT mode)*.)

The exact rules and limits of these keys are in *Making and changing blocks*.

**Shift+Enter needs help from the terminal.** Old-style terminals send the same thing for `Enter` and `Shift+Enter`. At start the app asks the terminal for the newer key reports that tell them apart. `Alt+Enter` and `Ctrl-J` do the same job and don't need those reports.

### `- ` still means "a block"
After its first line, a block can't keep a line that starts with `- `: that line starts a new block, and the lines after it leave the block too. That one rule covers typing (see *Typing*), pasting (see *Pasting: the rules*) and importing.

A line that is only `-` (blank space after it doesn't matter) counts as `- ` too. Left on a later line of a block, it is saved as a new child block, which takes the lines after it. The `-` is gone when the page is opened again.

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
    - milk                 - milk
    - eggs                 - eggs
      - six                  - six
```
When the text starts with a `- ` line, that line's indentation is not counted. If a later `- ` line is further left, it is a top-level block, and the lines after it count from there. So a part copied out of an indented list keeps its shape.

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
The `- ` and the indentation are **not** stored: they are drawn again every time the page is shown. A block row holds its own text (all its lines), which block is its parent, and its position among its siblings. Its other columns are in *The tables*.

---

## The editor, in detail

log-vault has its own small text editor. A ready-made one (`tui-textarea`) was used before, but it can't wrap lines, and it keeps one undo list per text box, while here a page is many blocks with one undo for all of them. The code is in `outline.rs` (edits on blocks, no state), `history.rs` (undo), `editor.rs` (keys, cursor, which row of the screen shows what) and `ui.rs` (the drawing).

### What the editor holds
- **Sections.** Each box of the page area is a *section*: a list of blocks. A block view has one section only.
- **Rows.** Each block is a row: its depth (0 = top level) and its text. The text may have several lines, split by line breaks. It never holds the `- `.
- **Never empty.** A section always has at least one block. An empty page is one empty block.
- **The cursor** is one place for the whole page: which section, which block, and where in the block's text.
- **The selection** is a second point in the same block, set when you start selecting. What lies between it and the cursor is selected.

### Writing and reading
**A block is being edited only in EDIT mode, with the cursor in it.** That one block is drawn for writing. Every other block, and every block in NAV mode, is drawn for reading.

| | Being edited | Every other block |
|---|---|---|
| Block reference | as written, `((id))` | the first line of its target, in the same 40 columns (see *Block references*) |
| Link with its own text | as written, `[text]((…))` | only the text (see *Links with their own text*) |
| Long lines | the `focused_block` setting | the `blocks` setting |
| A line that is not wrapped | scrolls sideways with the cursor | from its start, cut with `…` |
| Selected text | marked | not marked |

A page keeps its cursor in NAV mode, so `Enter` goes on where you were, with the same selection. In NAV the cursor's block is drawn like any other, but its box has the highlighted border while you are on the page column, and the page scrolls to keep its row in view. With a row of the hierarchy list selected, it keeps that row in view.

If the two wrap settings differ, or the block has a link with its own text, it can take more or fewer rows when it starts or stops being edited, and the rows below it move.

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

- **Wrapped:** a line too long for the page continues on the next row, broken after the last space that fits. A word longer than the whole row is broken where the row ends.
- Wrapping only changes the screen. The stored text is the same either way.
- **Pages list:** with `pages_list` on, a long name goes on to more rows, lined up after the `# ` (see *Pages and the pages list (right)*). The journals list has only dates, which fit when the terminal is at least 56 columns wide.

#### How the pages list wraps without loading more
The pages list never loads the whole graph: it fetches one name per row on screen (see *What makes the lists fast*). When names wrap, they take more rows than there are, so not all are drawn. The list then starts as late as needed to show the open page in full, and at the beginning of a name, unless the open page's own name needs more rows than the list has. Clicking a row opens the name that row belongs to. `PageUp` / `PageDown` still move by as many names as the list has rows, which with wrapping can be more than one screenful.

### Typing
- A character goes in at the cursor, or replaces the selection.
- **`- ` at the start of a line** is the one special case. When you type a space and everything before the cursor on that line is `-` (white space before the `-` is allowed):
  - on the block's **first line**, the `-` is removed: the block already is one.
  - on a **later line**, that line and every line after it in the block become a new block, right below. The cursor goes to its start.
- `-` followed by anything but a space is plain text.

### Making and changing blocks
| Key | Rule |
|---|---|
| `Enter` | The text after the cursor goes to a new block on the row right below, with the cursor at its start: the first child if the block has children, otherwise the next sibling. At the end of the text that block is empty. Next to a line break, the break is used up, so no empty line is left. A reference to a block or a file is never broken: inside one, the break is after it. Selected text is removed first. |
| `Enter` at the start of a block with text | An empty block above, on the same level. The cursor stays with the text, which keeps its block, so references to it and its children stay too. |
| `Enter` in an empty nested block | The block goes one level up, with its children, as with `Shift+Tab`. Pressed again and again, it goes up to the top level of its box; from there on `Enter` makes new blocks. A block with only white space is empty. Not if a sibling comes after the block: that one would become its child. Then `Enter` makes a new block below. |
| `Shift+Enter` (`Alt+Enter`, `Ctrl-J`) | A line break at the cursor. |
| `Tab` | The block goes one level deeper, with all its children. It becomes the last child of the block above it at its own level. Not possible for the first block of a box, or a block already one level deeper than the block above. |
| `Shift+Tab` | The block goes one level up, with its children. Not possible at the top level. Its later siblings stay where they are, so they become its children. |
| `Backspace` at the start of a block | The block joins the block above: its text goes on the end of that block's text, with no space between. The cursor goes to where the two meet. Its children are kept: they end one level below the block above, or keep their level if that block is deeper than the joined one. Nothing happens at the start of a box's first block. |
| `Delete` at the end of a block | The block below joins this one, by the same rule. Nothing happens on a box's last block. |

- **Why joining keeps the children:** deleting a line of text should never delete a subtree you didn't select.
- **Joining never crosses boxes.** A block of the page can't join a linked reference, or the other way round: they are stored on different pages.

### Moving the cursor
| Key | Rule |
|---|---|
| `←` / `→` | One character. At the start of a block, `←` goes to the end of the block above; at its end, `→` goes to the start of the block below. |
| `↑` / `↓` | One row on screen. In a wrapped block, the next row of the same block. On a block's first / last row, the nearest row of the block above / below. |
| `Home` / `End` (`Ctrl-A` / `Ctrl-E`) | `Home`: start of the row on screen. In a wrapped line, that is the wrapped row, not the whole line. `End`: towards the end of that row; on the last row of a line, to its end. |
| `PageUp` / `PageDown` | As many rows as the page area is high. |

(How to use the mouse: the manual, *Mouse*.)

- **`↑` and `↓` keep their column.** After a short row, the cursor comes back to the column it started in. `PageUp` and `PageDown` keep it too. A key that moves the cursor another way, or changes the text, forgets that column.
- **Blocks and boxes read as one document.** The arrows cross from one block to the next, and from a box's last block into the next box's first. Moving into another box saves (see *Saving while you write*).
- The page scrolls to keep the cursor in view: after a key press, when a page opens, and when the window changes size. Not after a save or anything else in the background, so what you scrolled to stays. The mouse wheel scrolls 3 rows at a time.

### Selecting, copying, pasting
- **`Shift` + any arrow, `Home` or `End`** selects from where the cursor was. The selection stays inside one block: at the block's first or last row, `Shift+↑` / `Shift+↓` goes to the block's start or end, and `Shift+←` / `Shift+→` stop at the block's edges.
- Any move without `Shift` ends the selection.
- **`Ctrl-C`** copies the selection, **`Ctrl-X`** cuts it, **`Ctrl-Y`** pastes.
- **With nothing selected, `Ctrl-C` copies a reference to the block with the cursor:** `((its id))` (see *Block references*). An empty block has none to copy, because it may not be stored. `Ctrl-X` does nothing then.
- **The three keys can be changed** by the same rules as the undo key (see *Ctrl-Z and Cmd+Z*). A key an action gives up is free for another one.
- **Typing, `Backspace` or `Delete`** with a selection removes the selected text first. `Backspace` and `Delete` then stop.
- **This clipboard is the app's own,** kept in memory and gone when you quit or open another graph. It never goes to the system clipboard, because journal text must not leave the database without you choosing to.
- **Dragging with the mouse selects nothing.** The app takes the mouse for clicks and the wheel, so the terminal can't select text and put it on the system clipboard. Most terminals have a key that turns their own selection back on while you hold it (`Shift`, `Option` or `Fn`). The app can't prevent that.
- **The terminal's paste** (`Cmd+V` on a Mac, right-click in many terminals) also works, in EDIT mode. The text arrives in one piece, so it is pasted, not typed: `- ` lines become blocks and the line breaks stay. In a one-line field (password, rename, graph name) the first pasted line goes into the field. In NAV mode a paste does nothing, so pasted letters can't act as keys.

### Pasting: the rules
The same for the app's clipboard and the terminal's paste.
1. `\r\n` and a `\r` on its own become plain line breaks.
2. Lines before the first line that starts with `- ` or is only `-` (spaces or tabs before it are allowed) go into the block at the cursor, as lines of that block.
3. From that line on, the text is read as blocks (*How text is read as blocks*, above). The new blocks go after the block and all its children. Their depth counts from the block's depth: a pasted top-level block becomes its sibling.
4. **Pasted into an empty block** with no children: the first pasted block takes its place.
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
| `Ctrl-K` | From the cursor to the end of the line. At the end of a line, the line break, so the next line joins this one. At the end of a block, nothing. Selected text makes no difference: it is not deleted, and the cursor counts. |

### Undo and redo, step by step
(Why it is built this way: *Undo and redo*, below.)
- **A run of edits is one step:** several characters typed in a row, or several presses of `Backspace`.
- **A run ends** when you pause for about 0.8 seconds, move the cursor (keys or mouse), move into another box, change from typing to deleting or back, or leave the page.
- **Changes to the blocks are one step each:** `Tab`, `Shift+Tab`, a join. With no text selected, so are `Enter`, a typed `- `, a paste and a line break. With text selected, removing it is a step of its own.
- **A step holds** only the blocks that changed, as they were and as they became, and the cursor before and after. Unchanged blocks before and after the change are not copied.
- **Undo** puts the old blocks back and the cursor where it was before the edit. **Redo** puts the new blocks back and the cursor where it was after.
- **A new edit after an undo** clears what could be redone.
- **Steps in linked-reference boxes** are part of the page's undo. Undo moves the cursor to that box, and the box is saved as usual.
- **Safety check:** before undoing, the step checks that the blocks still look the way it left them. If not (the page was changed from elsewhere), nothing is changed, and that page's steps are dropped.

### Saving while you write
- A save happens about 0.8 seconds after you stop typing, when you press `Esc`, when the cursor moves into another box, when you change page, and when you quit.
- Only boxes that changed are saved, each to its own page.
- **Empty blocks at the end of a box are not saved.** They are only a place to type. An empty block between two others is kept.
- An emptied linked-reference box is saved only when you leave the page (see *Linked references*).

---

## References: how pages come to exist

- Writing `[[Alice]]` in a block and saving creates the page *Alice* if it doesn't exist.
- **A link opens at `[[` and closes at the first `]]`.** The name is what is between them, without the white space at its ends: `[[ abc]]` links to *abc*. Writing and saving leave that space in the text; the task key writes a state's link again without it.
- **A page name** in a link, a tag, a rename or an import: not empty, no white space at its ends, no line break, no `[[` or `]]`, not starting with `[` and not ending with `]`. Length is not limited.
  - A single `[` or `]` inside is fine: `[[a]b]]`, `[[todo [x] list]]`. So is a dot at the end: `[[v1.]]`.
  - Why not at the ends: `[see [[Rust]]]` must link to *Rust*, not to *Rust]*. So every allowed name reads back as itself from `[[name]]`.
  - `[[[Go]]` links to *Go*: of a run of `[`, the last two open the link.
- **What is not a link is plain text:** `[[]]`, `[[ ]]`, `[[x` with no `]]` after it, `[[ [abc]]`.
- **A page link can have a text of its own:** `[my teacher]((Alicia Keys))` (see *Links with their own text*).
- **One kind of link has no `[[ ]]` or `#`:** a task state as the first word of a block, `TODO buy milk` (see *Tasks*).
- **Code is not read:** `[[ ]]` inside `` `inline code` `` or a ```` ``` ```` fenced code block is not a reference. After a ```` ``` ```` line that is never closed, the rest of the block is code. A single `` ` `` with no second one on the line is not code.
- `[[2026-12-01]]` references that day's journal and creates it if needed, also for a future date.

### Names ignore case
`[[Rust]]`, `[[rust]]` and `#RUST` are one page, as in Logseq.

- **Your text keeps the case you typed.** Writing and saving never change `[[rust]]` into `[[Rust]]`. A rename or merge writes every link to the page again (see *Rename and merge*), without white space inside `[[ ]]`. An import changes a link whose spelling is not the page's name (see *What becomes what*).
- **Opening a link shows the page's own name.** After following `[[rust]]`, the title, the pages list and the way back say *Rust*.
- **Two names are compared by their *key*,** the name in lower case. Only `name_key` in `lv-core` makes it. Each character is folded by itself, so the key of `a/b` is the key of `a`, a `/`, and the key of `b`.
- **Every script that has case is folded** (Latin, Greek, Cyrillic, …). Devanagari, Bengali and other scripts without case have nothing to fold.
- **Edges that stay two pages:** *Straße* and *STRASSE*; Turkish `I` and `ı`; a Greek word ending in `ς` and the same word in capitals; and a letter written two ways in Unicode (`é` as one character, or as `e` and an accent).
- Graph names are not page names: *work* and *Work* are two graphs.

### Tags: `#name`
`#Alice` is the same reference as `[[Alice]]`: it creates the page, is in the reference index, shows under linked references, opens like any link, and follows a rename.

- **It starts** with a `#` at the start of a line or after white space. So `a#b` is plain text, and so is the `#` in `https://x.org/#top`.
- **It ends** at white space, at the next `#`, or at the end of the line. Punctuation at its end (`, . ; : ! ? ) ] }`) is not part of it: `#tag,` and `#tag.` are the tag *tag*. A dot inside stays: `#v1.2`.
- **A `#` right where a tag stopped starts the next tag:** `#a#b` is the two tags *a* and *b*. The text stays `#a#b`.
- **A name with spaces, or with a dot at its end,** is written `#[[Rust book]]`, `#[[v1.]]`.
- **Not a tag:** `# Heading` (white space after the `#`), `##`, a `#` inside code, and a plain tag whose name would hold `[` or `]`, such as `#[a link](…)`. A `]` at the very end is punctuation: `#tag]` is the tag *tag*.
- A tag is found as soon as it is saved. A pause while typing `#proj` may create the page *proj*; it goes silently when the tag grows into `#project` (see *When a page exists*).

This rule is our own. Logseq's may differ at the edges (which punctuation ends a tag), so an imported graph can link a few tags differently than Logseq did.

### Opening a link
A page link (`[[x]]`, `#x`, or a task word such as `TODO`) opens its page.

**There is one way to open a link: a box asks which one, and `Enter` goes there.** This holds for every kind of link, also when there is only one, so a slip of the finger doesn't take you away from your writing.

(How to use it: the manual, *Links to pages and blocks*.) With `Ctrl-]` and no link at the cursor, the first one is chosen.

- **The box lists every link of the block,** in the order of the text, each target once.
- **A linked block shows up to 3 rows of its text,** and so does a long web address.
- **When the links don't fit, the box scrolls.** The chosen one is whole when the screen has room for it.
- **When there is nothing to open, a message says why:** the block has no link, the page or block is open already, or the block no longer exists.

(How to use it: the manual, *Mouse*.)

### Web links
- **What counts:** `http://` or `https://` in lower case, not right after a letter or digit. It ends at a space, `<`, `>`, `"`, a backtick, or where another link may start (`[[` or `((`). Punctuation at the end belongs to the sentence, and so does a closing bracket that was not opened in the address. So `[label](https://x.org).` works, and so does `https://x.org/a_(b)`.
- **Not in code,** and not inside `[[ ]]`.
- **On screen** it stays as written.
- **It is not in the reference index.** It doesn't point at anything in the graph.
- **In the box of links** `Enter` opens the browser, and `c` only copies the address. Opening a page already tells the site your network address, your browser, and the time. With the copy you decide where to open it, or whether at all.
- **Opened:** the browser gets the address, and may keep it in its history. Nothing else is sent, and nothing before you choose it in the box. The system's command gets the address as an argument, so it is in the list of running programs for a moment.
- **Copied:** the address is on the system clipboard. The system's own command puts it there: `pbcopy` on a Mac, `wl-copy` or else `xclip` on Linux. It gets the address as its input, not as an argument, so the address is not in the list of running programs.
- **`c` does nothing on a page or a block:** nothing else of the journal goes to that clipboard.

### Block references
`((6b15846e-7042-4fae-a3b3-ab01d6725f89))` in a block points at the block with that id, as in Logseq.

- **What counts:** `((`, the id's 36 characters (upper or lower case), `))`, and nothing else inside. Anything else in `(( ))` is plain text, unless a `[text]` is right before it (see *Links with their own text*).
- **Not in code,** as for page links. `[[((…))]]` is a link to a page with that name.
- **On screen** it is shown as the first line of its target, underlined. Your text isn't changed.
  - It always takes the 40 columns of `((id))`. A shorter line is centred in them, a longer one is cut with `…`. So a block has the same rows when you write in it and when you read it.
  - Only one level is filled in. A reference inside the shown text stays as written, so two blocks that point at each other can't loop.
  - An edited target shows its new text after the save.
  - In the dim rows above a linked reference it is filled in too.
- **To open the target,** see *Opening a link*. All 40 columns are the link, also where the text shown has a page link in it.
- **To write one:** (How to use it: the manual, *Links to pages and blocks*.)
- **The target may not exist:** it was deleted, or it was never in the export. The reference is then shown as written, dim, and is filled in again if the block comes back. A target with no text is shown the same way.
- **A reference doesn't keep its target alive,** nor any page.
- **A page rename never touches it.** It holds an id, not a name.

### Links with their own text
`[text]((…))` is a link that is read as *text*. It looks like Markdown's `[text](address)`; the double brackets say that it points inside the graph.

| Written | Points at |
|---|---|
| `[how I started]((6b15846e-7042-4fae-a3b3-ab01d6725f89))` | a block |
| `[the plan]((file:6b15846e-7042-4fae-a3b3-ab01d6725f89))` | a file |
| `[my teacher]((Alicia Keys))` | a page |

- **It is a link like the others.** It makes the page if it doesn't exist, is in the reference index, shows under linked references, counts for heat, and opens in the same way.
- **The text** is on one line, is not empty, and has no `[` or `]`. A link or a tag written in it is plain text.
- **Nothing between `]` and `((`.** With a space, `[text] ((id))` is plain text and a normal reference.
- **What is in `(( ))`** is read as an id, then as `file:` and an id, then as a page name. White space at the ends of a name is dropped.
- **It ends at the first `))`.** A `)` that was opened in the name belongs to it, as in a web address: `[x]((Yoga (plan)))` links to *Yoga (plan)*.
- **A few page names don't fit:** one with `((` or `))` in it, one that starts with `(` or `file:`, and one that looks like an id. They are not offered while you type such a link.
- **Not in code,** as for all links.
- **A page rename** keeps the text and changes the name. If the new name doesn't fit, the link becomes `[[new name]]` and the text is lost: a link that works matters more.
- **On screen** only the text is drawn, underlined, and dim if the block or file is gone. In the terminal app the block you write in shows the whole link, which is longer. So the rows below can move when you start or stop writing in it. Padding, as for `((id))`, would leave a gap in the middle of a sentence.
- **Where a block is shown for choosing,** only the text is shown there too. Search finds the block by the text and by the page name.

### Files
Any file can be stored in the database: an image, a PDF, a table. A block points at it with `((file:6b15846e-7042-4fae-a3b3-ab01d6725f89))`. Files are added in the Mac app, by drag and drop or as a screenshot, or come in with a Logseq import. A file is never linked to by a path: `((file:id))`, or `[text]((file:id))`, is the only form.

- **What counts,** and where, is the same as for a block reference. `file:` is in lower case.
- **On screen** it is the file's name, in the 45 columns of `((file:id))`, drawn as a block reference is.
- **The name is not in your text.** It is only in the table of files. Written in the text it would be a second copy, and names break links: `Invoice #12.pdf` would make a tag.
- **Where a block is shown for choosing** (search results, suggested blocks, what a block reference shows), the name stands in place of the reference.
- **A file stays until you delete it,** whether a block points at it or not. So undo can always bring a reference back. Both apps have a list of all files, and they are deleted there.
- **The files list** (the manual, *Files list*) shows all files of the graph, read anew each time it opens. `Enter` there is a search for the file's name, so it can also find blocks that hold a file with a similar name. Sizes are counted as the Finder does: 1 MB is 1,000,000 bytes.
- **Deleting is for good.** The blocks are not changed: the reference is then shown as written, dim. The database gets smaller by the size of the file.
- **A file belongs to one graph,** as a page does.
- **Stored in parts** of 256 KB, 32 of them (8 MB) in one write (in an import: all in the import's one write). So your text can be saved in between, and a big file is never in memory as a whole. The size and the MD5 are written last. A file that was cut off has none: it is not in the list, and is removed when the database is next opened.
- **The same file twice:** the MD5 of the contents is stored with each file. When you add a file with the size and the MD5 of a stored one, the app asks whether to use that one or to store it again. The names don't matter. A new file is read for this only if a stored one has the same size. MD5 is good for noticing a copy, not for security: someone can make two different files with one MD5 on purpose. Then *Store it again* keeps both.
- **A thumbnail** is a small picture of an image or of the first page of a PDF. The Mac app makes it when the file is first shown, and keeps it in the table. Empty means that none was made yet; a value of no bytes means that none can be made. So the table itself says what is still to do, and no list of jobs is stored.
- **To show a file,** the Mac app reads it into memory. It is never written to the disk outside the database.
- **A screenshot** in the Mac app is never a file on disk: the app asks the system for the pixels, makes a PNG in memory and stores that. It doesn't use the clipboard or the system's `screencapture` tool, which writes a file. It always lands in a new block at the end of today's journal, as `[Screenshot 2026-12-29 14:03:22]((file:id))`, so the time is in your text and can be searched.
- **The original stays where it was,** not encrypted, until you delete it yourself.

### The reference index
Every block's page references are also stored in a separate table: one row per (block, page it references). Block references and file references have a table of the same kind each: one row per (block, id it points at). All are updated in the same write as the block, only for blocks whose text changed.

So "Which blocks mention *Alice*?" is one lookup in the index, not a scan of every block in the graph. Linked references, rename and page clean-up all use it.

The index is a copy of what the text says, so it can drift if there is a bug. Debug builds check after every write of pages or blocks that the index of the written graph matches the text (see *Integrity: the rules that must always hold*).

---

## Graphs

A graph is a named set of pages inside the one database. Use them to keep things apart: *Personal*, *Work*.

- **Graphs share nothing.** A page, a reference, a linked reference, a search and a link suggestion all belong to one graph. `[[Alice]]` in *Work* and `[[Alice]]` in *Personal* are two pages. The integrity check verifies that nothing crosses graphs.
- **One password for all of them.** Graphs are not separate files: unlocking the database unlocks every graph.
- **Names:** not empty, spaces around them are dropped, no two the same. Case counts: *work* and *Work* are two graphs. There are no other limits.
- (How to make graphs: the manual, *Start* and *Graphs list*.)
- **Which graph opens:** the one you used last. That is stored inside the database (table `meta`), so nothing outside the encrypted file says which graphs you have or use.
- **Switching** saves and leaves the open page (an empty page is removed, as on any leave), then opens the other graph on today's journal. Cursor and undo are kept per graph and page until the app quits. In the Mac app they end with the switch: another graph starts as if the app had just been opened.
- **Renaming** changes only the name. Pages, references and the search index hang on the graph's number, so nothing else is written.
- (What an import writes into: the manual, *Import from Logseq*.)
- **Not there yet:** deleting a graph, moving or linking pages between graphs, searching all graphs at once.

---

## Journals

- A journal is a page named by a date, written `YYYY-MM-DD` with the zeros, and a real day. `2026-01-06` is a journal; `2026-1-6` and `2026-02-30` are ordinary pages. `is_journal` is stored with the page so lists can filter on it, but it always follows from the name.
- **Today** is, in the terminal app, the day the app started; it does not roll over at midnight. The Mac app stays open in the background, so there today becomes the new day at midnight. The day on screen doesn't change with it. If the clock is set back, today stays until the clock has caught up.
- **An empty day is not stored.** Opening a day creates nothing. The page row is written only when you type something into it (or a reference names it).
- (What can't be renamed: the manual, *Rename and merge*.)

### The journals list (left)
The list has **one row per day**, newest at the top, going back without end. Rows are computed from the date (top row minus row number), not loaded.

- **The top row is today.** Days after today are not listed, written or not. A journal for a later date (e.g. created by `[[2027-01-01]]`) is reached through its reference; listing it would add a row for every empty day up to it.
- **The column is as wide as a date** (14 columns with its border), whatever the *Page width* setting: that only shares the rest between the page and the pages list. On a terminal under 56 columns it is a quarter of the width. Full screen and the graphs list change it.
- **The wheel scrolls the list without opening a day.** It stays there while the app saves and reads in the background. A key press, or opening a page, brings the open day back into view.
- A day with text is drawn normally, and so is the open day. Any other day that is not stored is dim.
- To draw this, the app asks the database for the stored journals **between the first and last date on screen**. Dates in `YYYY-MM-DD` sort as text, so this is one range lookup on the page-name index.
- A past day is stored on the first save. (How to write on one: the manual, *Moving around (NAV mode)*.)

---

## Pages and the pages list (right)

(What the list holds and what is above it: the manual, *Editor*.)

- Each name starts with a drawn `# `, like the `- ` of a block. When a long name wraps, its other rows line up after the `# `.
- **Only the rows on screen are loaded.** The app asks for "rows *top* to *top + height*" of the A→Z list (`LIMIT`/`OFFSET` on the page-name index), plus the total count. With 10 pages or 50,000, the list holds only what fits on screen.
- `↑` / `↓` in the list asks the database for the page right before or after the open one. So every page can be reached, and the visible window follows you.
- **Every step of the wheel counts.** Rows are loaded in the background, so a fast wheel is ahead of the answers. Each step starts where the last one ended, not at the rows that are loaded.
- The lists are refreshed after every successful save, with the same window, and after every page change, with the pages list scrolled, if needed, to hold the open page. A page that appears or disappears shows up at once.

### When a page exists
**A page exists only while it has its own text or something references it.**
- Own text = at least one non-empty block.
- References = at least one row in the index pointing at it.

When a save removes a page's last reference or last text, the page is deleted **in the same write**. Only pages that just lost something are checked.

- (What you see when a page goes: the manual, *When pages disappear*.)
- **Removals are announced** in a message.
- **Except** pages created during this visit to the page you are editing: they disappear silently. A saved `[[Ali]]` on the way to `[[Alice]]` creates *Ali* for a moment; an unclosed `[[Ali` creates nothing. Journals are also removed silently.

There is no "delete page" command: a page goes away when it is no longer used.

---

## Linked references

(What is shown: the manual, *Linked references*.)

- **The blocks above a linked block are shown too:** one dim row each, outermost first, between the title and the block.
  ```
  ┌ 2026-12-24 ──────────────────────────────┐
  │ India has many [[National Park]]s        │ dim
  │   MP has a few of them too.              │ dim
  │     - People can spot [[Tiger]] in those │ the linked block
  └──────────────────────────────────────────┘
  ```
  - A row above has no `- ` and is indented as on its page. It shows the first line of its block, cut with `…` when the line is too long or the block has more lines.
  - It can't be edited.
  - The linked block is drawn one level deeper for each row above it.
  - A click on it opens that block alone (see *Block view*). A right click on a link in it asks to open the link.
  - They come from the blocks of the source page, which are loaded anyway to show the linked block.
- Two linked blocks of one page are two boxes. A block above both is drawn in both.
- A click on a box's title opens the page it lives in, with the cursor in the linked block.
- Journals come first, newest first; then other pages, A→Z.

### Each one is its own editor
The page area is a stack of editors, each in its own box. **An edit of a linked reference goes into the original block**, e.g. in the journal where it was written. Nothing is copied into this page.

How the app knows which block to write: when the page loads, the database worker gives each linked reference a key and remembers which block that key stands for. Saving the box sends the key and its blocks, each with its id; the worker replaces just that block and its children. The other blocks of that journal keep their id, text and edited time; only a changed position is written.

- A linked reference stays on screen while the page is open, even if the `[[reference]]` is edited out of it.
- Emptying a linked reference deletes the block from its source page, but only on leaving the page. Until then the empty box stays, to retype or undo.
- The delete happens in the save just before leaving. If the leaving then doesn't happen because there was no page to go to or a rename was refused, the block is already deleted, so its empty box is taken off the page. The page's undo steps are dropped with it.

---

## Block view

A block view is Logseq's zoom. (How to use it: the manual, *Block view*.)

```
┌ 2026-12-24 ──────────────────────────────┐
│ India has many [[National Park]]s        │ dim: the block above
│   - MP has a few of them too.            │ the open block
│     - People can spot [[Tiger]] in those │
│     - Kanha is the best known.           │
└──────────────────────────────────────────┘
```

- **It is a linked reference shown alone.** The box has the page's name as its title. It is drawn, edited and saved as a linked reference is: a save rewrites that block and the blocks under it, on its page. There is no second way to show or store a block.
- **The open page is the page the block is on.** The lists mark that page, and rename works on it. There is no *Hierarchy* list and there are no linked references.
- **Ways in** (the manual has them all): `Ctrl-B` works in the page's own text and in a linked reference.
- **Ways out:**
  - From a top-level block, `u` in NAV opens the whole page with the cursor in that block.
  - In EDIT, `Ctrl-O` goes back to where the first block view was opened from. Going from one block view to another adds nothing to the way back. If that page is open already (after `u`, or a click on the title), it goes to the page before it.
- **Emptying the open block** deletes it from its page on leaving, as for a linked reference. If the leaving then doesn't happen, for the same two reasons, the whole page opens instead: there is nothing left to show.
- **Nothing is remembered** about a block view after leaving it: no cursor, no undo steps.

How the block is found: by its id, which its row carries (see *Block identity*). The page is saved first, so what is on screen is what opens.

Limits:
- After leaving a block view by a link, `Ctrl-O` leads back to the whole page, not to the block view. The way back holds page names only.

---

## Hierarchy

A `/` in a page name puts the page under another, as Logseq's namespaces do: *Projects/log-vault* is under *Projects*.

- **A hierarchy name** has a `/`, and every part between the `/`s is not empty and has no white space at its ends: `a/b/c`. In any other name (`a / b`, `a//b`, `/a`, `a/`) the `/` is a plain character and the page is under nothing. `parent` in `lv-core` owns this rule.
- **The parent** of `a/b/c` is `a/b`, whose parent is `a`. Case is ignored: *Projects/X* is under *projects*.
- **Parents are not stored for being parents.** The hierarchy is read from the names. A link to `a/b/c` creates the page `a/b/c` only.
- **A page with pages under it shows a *Hierarchy* list:** every page under it, as a tree, A→Z whatever the case. A part on the way with no page of its own (`b`, when only `a/b/c` is stored) is a row too, and opens like any page: empty, with its own list.
- **The list is read-only.** (How to use it: the manual, *Hierarchy*.)
- **The pages list stays flat.** It is sorted by key, so a parent's pages come soon after it.

The pages under one need no table: their keys start with the parent's key and a `/`, so they lie in one range of the name index, from `key/` up to (not including) `key0`, `0` being the character right after `/`. One range read finds them, however many pages the graph has. `is_under` in `lv-core` then drops names in the range that are not in the hierarchy (`a/ b`), so the rule stays in one place.

---

## Tasks

A block is a task when it links to a state: one of the pages *LATER*, *TODO*, *DOING* and *DONE*. There is no other kind of data behind it. `lv-core` owns the states and the text rules here.

- **Written as in Logseq,** a state is the first word of the block: `TODO buy milk`. It must be at the very start, in capitals, and followed by white space or nothing. So `Todo buy milk`, `TODO: buy milk`, `buy milk TODO` and `## TODO x` are plain text.
- **All forms are the same link,** the plain word and those with `#` or `[[ ]]` (`#[[TODO]]` too), found by the same function as every other link. So the plain word is in the reference index, creates the page, shows under its linked references, and opens like any link.
- **A block with two states** is on both pages and in both counts. Its own state is the first one in the text.
- A block that begins `DONE deal` is a task too, meant or not. Logseq does the same.

### The task key
(How to use it: the manual, *Tasks*.)

- A block with no state gets the plain word: `TODO buy milk`. A state that is there is changed in place and keeps its form: `#todo` becomes `#DOING`.
- After DONE the state is taken out, so four presses on a block with no state give back its text. One space or line break goes with it: the space after it, unless something other than a space or an opening bracket stands right before the state (`a[[DONE]] b` becomes `a b`); or the line break after it, when it is alone on its line; or the space before it, when it ends its line or stands before one of `, . ; : ! ? ) ] }`. Otherwise the state goes alone. Two lines never join, and words with a space on each side of the state keep one.
- A block that starts with a code fence gets `TODO` on a line of its own, since on the fence's line it would break the fence.
- The cursor stays on its character. One press is one undo step.
- `Cmd+Enter`, Logseq's key, does the same where the terminal sends it (see *Ctrl-Z and Cmd+Z*).

### The Tasks box
Above the pages list: always all four states, each with the number of blocks in the graph that link to it. Each number is one count in the reference index, refreshed with the lists. Nothing is ever taken off the DONE count by itself.

- In NAV, `↓` from DONE goes to the first page.
- A state with tasks is also in the pages list. Only one of the two lists has the pointer `▶`: the Tasks box while it has the focus, otherwise the pages list.
- The box needs 6 rows and leaves the pages list at least 5. On a shorter screen it is not shown.

**A state's page can't be renamed**, not even its case: the plain word `TODO` is always the page *TODO*. Another page can be renamed to *TODO*, and its links become tasks; if a page *TODO* exists, the two merge after you confirm (see *Rename and merge*). The page has the spelling of what created it: created by the link `#todo`, it is named *todo*. The box still says TODO.

**Turned off** (`[tasks] enabled = false`), the box and the dimming of `DONE` blocks are gone, and the key changes no text. The words are still links and the pages are still there: the setting is about the screen, and the reference index must not depend on it.

---

## Rename and merge

(How to rename or merge, and what is refused: the manual, *Rename and merge*.)

- When *Alice* is renamed to *Alicia*, the reference index finds the links to rewrite, so only blocks that mention *Alice* are read and written.
- **Tags:** if the new name can't be a plain tag (it has a space, a `#` or a square bracket, or ends in punctuation), the tag becomes `#[[Alicia Smith]]`. A tag written `#[[Alice]]` keeps its brackets.
- References inside code are left alone.
- **A rename that changes only the case** is never a merge.
- **Of the pages under it, only the start of each name changes:** *a* to *z* also makes *a/b/c* into *z/b/c*. A parent with no page of its own can be renamed too: its pages move.
- **Refused: a name its pages could not sit under.** Renaming *a* to `x/` would make *a/b* into `x//b`, which is under nothing. A page with nothing under it can take such a name.
- **In a merge,** *Alice*'s moved blocks keep their identity, all references point to *Alicia*, and *Alice* is deleted. *Alicia* keeps its spelling; the rewritten links have the name as you typed it. When pages under it land on existing pages too, you are asked once for all (`"z/b" and 2 more already exist`), and each pair is merged.
- **The way back and the recent pages follow the rename:** `Ctrl-O` opens the page under its new name.
- All of it is one transaction: there is never half a rename.
- **The Mac app keeps pages in memory,** with links that may have the old name. So it saves everything first. After the rename it reads the pages on screen again, and lets go of the renamed page and of those off screen, with their undo.

---

## Saving

(What a failed save shows, and quitting when it fails: the manual, *If something goes wrong*.)

- **Automatic.** About 0.8 seconds after you stop typing, and also when you change page, enter NAV, follow a link, or quit.
- **In the background.** Saves run on a separate worker thread, one after another, in order. You can type while a save runs; the next save compares against the finished one.
- **Only what changed is written:**
  1. The page's blocks are sent to the database worker, each with its id.
  2. Each is compared with the stored block that has the same id (see *Block identity*).
  3. Unchanged blocks are not touched. Changed ones are updated, new ones inserted, missing ones deleted.
  4. The reference index is updated only for blocks whose text changed.
  5. Only the saved page and pages that lost a reference are checked for removal.
- **If a save fails,** the text counts as unsaved. Until it is saved, links, lists, `Ctrl-O`, graphs and renames don't leave the page, since the text is only on the screen. The exception is a linked reference whose block no longer exists: there is nowhere to save it, so it does not keep you on the page.

Known gap: if you type without ever pausing, nothing is saved until you pause, press `Esc`, change box or page, or quit.

### Block identity
Every block has an id: a UUID, such as `6b15846e-7042-4fae-a3b3-ab01d6725f89`. It never changes. Block references point at it, and a save finds the stored block by it. Nothing is guessed from the text: a block edited, moved and given new neighbours in one save is still the same block.

- **A block has its id from the moment its row is on screen.** New ones are random. Imported blocks keep the one Logseq gave them.

| You do | The id |
|---|---|
| Type, `Tab`, `Shift+Tab` | stays |
| `Enter`, a typed `- ` on a later line | the old block keeps its own, the new block gets a new one. The old one is the one with the text before the cursor, or at the start of a block the one with all of it |
| Join two blocks | the upper one keeps its own, the lower one's is gone |
| Undo, redo | every block has the id it had, even if its deletion was already saved |
| Paste | new ids. If the paste starts with a block and goes into an empty block with nothing under it, its first block keeps the id of that empty block |
| Rename or merge pages | stays |

- **No two blocks of a graph have one id.** Two graphs may: one export can be imported twice.
- **Known edge:** a line inside a block can come to start with `- ` without being typed so (you delete the characters before it). It is stored as a block of its own, and that block gets a new id at each save while the line stays inside its block.
- **Copying or cutting a block's text and pasting it makes a new block.** Only a merge moves blocks to another page with their ids.

---

## Undo and redo

(How to use it: the manual, *Writing (EDIT mode)*.)

- **Undo covers the whole page**, not one block: typing, new blocks, joins, indents, pastes, and edits made in linked-reference boxes.
- **One step is one run of typing.** A pause, moving the cursor, switching between typing and deleting, or any change to the blocks themselves (Enter, Tab, join, paste) starts a new step (see *Undo and redo, step by step*).
- **A step stores the blocks it changed, before and after**, and where the cursor was. Undo puts the "before" back. Nothing is replayed backwards.
- **A page that keeps its name keeps its own steps until you quit.** The steps of a block view are not kept after you leave it, nor those of a page left with an emptied linked-reference box.
- **If the page was changed from elsewhere** while you were away (a rename rewrote a reference, a merge, an edit through a linked reference on another page), its steps are dropped. On that visit, the first undo that finds nothing to take back says so, once. Text is never guessed at.
- An edit made through a linked reference belongs to the page you were on when you made it.
- The newest 1,000 steps per page are kept.

### Why this lives in memory, not in the database
Undo steps, cursor positions and scroll positions are forgotten when you quit. They would be reset at the next start anyway, so a table would add a database write for every keystroke and cursor move and gain nothing. And undo steps hold text you deleted: in memory it is gone when the app closes, in a table it would stay in the file.

### Ctrl-Z and Cmd+Z
A terminal app only gets a Cmd key if the terminal passes it on. So there are two sets of keys:

- **`Ctrl-Z` / `Ctrl-R`: the keys that are set.** Ctrl keys reach the app in every terminal. They can be changed, in `[keys]` or on the options screen. Shift is allowed with Cmd only: many terminals send the same thing for `Ctrl-Shift-Z` as for `Ctrl-Z`.
- **`Cmd+Z` / `Cmd+Shift+Z`: always on.** They are checked after the keys that are set, so they never get in the way.

**When Cmd reaches the app.** At start the app asks for the newer key reports (the ones that tell `Shift+Enter` from `Enter`), where the terminal has them. Such a terminal can report Cmd, but many keep Cmd keys for themselves. That is why the set keys are Ctrl by default. (How to use it: the manual, *Cmd+Z on a Mac*.)

### Where the cursor starts
- A block view: its first row.
- A page visited since the app started: where you left it, if it kept its name, was not changed from elsewhere since, and was not left with an emptied linked-reference box.
- Any other journal: in an empty block at its end, added if the last block is not empty.
- Any other page: its first block.
- A page opened at one block, as from a search result (see *Opening a text result*): in that block instead, if it is still there.

---

## Settings

(How to use it: the manual, *Options* and *Config file*.)

**Your file stays yours.** Only the value that changed is touched. Comments, blank lines, order and spacing stay byte for byte, whichever way the setting was written (`[wrap]` + `blocks = true`, `wrap.blocks = true`, or `wrap = { blocks = true }`). This is why the `toml_edit` crate is used for writing. A setting not yet in the file is added, and a missing file is created.

The file is written only if the app accepts the result. So a file with a mistake is left alone, whether it can't be read as TOML or holds a setting the app doesn't accept. The change then applies until you quit, and a message says the file has a mistake. The same happens, with the reason, if the file can't be written. The one exception is a change that corrects the mistake: if the page width in the file is 5, a new page width from the options screen takes its place and is written.

**The Mac app has a file of its own,** `gui.toml` in the same folder. It is read and written by the same code, so all of this holds for it too. It uses only `[tasks] enabled`, `[mouse] left_click_asks` and `[theme] accent` as `#RRGGBB`.

The config file holds settings only, never journal text, so it is a plain file outside the database.

---

## The database, and why it is built this way

### One encrypted file
Logseq keeps one Markdown file per page. Each file name, size and modified time is visible to the operating system, backups, and search indexes, even if the contents were encrypted: they show which days you wrote on and how much.

log-vault keeps **everything in one SQLCipher file**, and SQLCipher encrypts all of it: text, page names, dates, the index. Of the database, only its total size and last change are visible from outside.

- **The password is never stored.** A wrong password fails to decrypt the file; the app can't tell it apart from a file that isn't a log-vault database, and says so.
- **Permissions:** the file is created readable only by you (`0600`). When the app makes the default folder, it makes it openable only by you (`0700`). A folder you name yourself (`log-vault <path>`) is left as it is.
- **Temporary data** of SQLite is kept in memory, not in temp files. The short-lived rollback file SQLite writes next to the database during a write is encrypted too.
- **Our copies of the password are wiped from memory after use.** Password fields are our own small input, not the text editor, which keeps undo copies. The database library also gets the password, in the text of a command. The app can't wipe that text.
- **One app at a time:** while an app has the database open, it holds a lock on a small file beside it, `log-vault.db.lock`. Both apps use the same database, and without the lock each could save its old text over what the other wrote. The file is empty and stays there; the system releases the lock when the app ends, also after a crash. Where no lock can be made, as in a folder you can't write to, the database opens without one.
- **The only other file the app writes is `config.toml`,** which holds settings only (see *Settings*). Even "which graph did I use last" is stored inside the database.

### The tables
```
graph      id, name (unique)
page       id, graph, name, name_key, is_journal  name_key unique per graph
block      id, uuid, page, parent, position, content, edited
block_ref  block, page                          the reference index: links to pages
block_link block, target uuid                   the reference index: links to blocks
block_file block, file uuid                     the reference index: links to files
file       id, uuid, graph, name, size, added, md5, thumbnail
file_part  id, file, position, data             the contents, 256 KB in a row
meta       key, value                           "this is log-vault", schema version, last graph
block_text the search index over block.content  (FTS5)
```

- **`name`** is the page's name as shown.
- **`name_key`** is the same name in lower case (see *Names ignore case*). It makes two spellings one page, and the lists are sorted by it. It is made in Rust, not in SQL: SQLite's own `lower()` and `NOCASE` know only English letters.
- **`id`** of a block is its row number. The other tables and the search index point at it, and the app keeps it in memory for linked references. It is never written in text or shown.
- **`uuid`** is the block's id everywhere else (see *Block identity*): 16 bytes, with an index, so a block is found by it in one lookup.
- **`edited`** is when a save last stored new text for the block, or made it, in seconds. A move, and the link rewrite of a page rename, do not change it. It is empty for an imported block until you edit it. Only heat uses it (see *Heat: which blocks come first*). Its index holds only the blocks with a time.
- **`block_link`** holds the id as written in the text, not a row number. So a reference to a block that doesn't exist can be stored, and is right again when undo brings the block back. **`block_file`** does the same for files.
- **`auto_vacuum`** is set to *incremental* when the database is made. Without it, SQLite would keep the space of a deleted file.

The schema version is 9. It changes when the tables do, and when what counts as a link does: the reference index of an older file would not match its text. There is no upgrade from another version: such a database is refused when it opens. (What you see then: the manual, *If something goes wrong*.)

### The search index
`block_text` is an SQLite FTS5 table over the text of every block. It is what makes text search fast (see *Search*).

- **Inside the encrypted file.** It keeps no second copy of the text: it points at the `block` rows.
- **It can't fall behind.** Triggers on `block` update it inside the same transaction as every insert, edit and delete, so a save, an import or a rename changes text and index together or not at all.
- **`trigram`:** the index stores every 3 characters in a row. A search word of 3 or more characters is found as any part of a word, in any language, whatever the case. The price: a search needs at least one word of 3 or more characters (see *What is searched, and how*), and the index is roughly as large as the text.
- **Created with the database.** No code adds it to a database made before it existed: nothing has been released, so such a database is created again.

### Why blocks are rows, not page text
Linked references, rename and merge all work on **single blocks**. With rows, each is a small targeted write:
- editing a linked reference rewrites one block (and its children) in the journal, not the whole journal;
- renaming *Alice* rewrites only the blocks that mention *Alice*;
- merging moves block rows to another page without touching their text.

With pages stored as text, each would mean loading, re-parsing and rewriting whole pages.

### Why `parent` and `position`, not indentation
Each block points at its parent and has a position among its siblings. So:
- there is exactly one order (positions are unique per parent);
- moving a block under another changes its row and the position of each sibling that came after it, not its text or its children;
- the text form (`- `, indentation) is generated, so it can never disagree with the data.

### Why ids are never reused
Row numbers count up and are never handed out again, so an old one can never land on a newer row. A block's UUID only ever comes back with the block itself: undoing its deletion gives it a new row number and its old UUID.

### Why the reference index is a table
Without it, every linked-reference view, rename and page clean-up would re-read every block of the graph; with it, each is a lookup (see *The reference index*). The cost is keeping it exact, which the integrity check guards.

### What makes the lists fast
`page` has a unique index on (graph, name_key). It serves every lookup of a page by name, the journal date range, the A→Z window of pages, and the pages under a page (see *Hierarchy*). The journal list and the page list load one window at a time, never all pages.

Current limit: a page's linked references are all loaded when the page opens. A page referenced from thousands of blocks loads them all.

---

## Integrity: the rules that must always hold

1. A page exists only while it has non-empty text or a reference (the open page waits until you leave it).
2. The reference index, to pages, blocks and files, equals what re-reading every block's text gives.
3. No orphans: every block is in an existing page, its parent is in the same page, every reference is written in an existing block, every page reference points at an existing page, and nothing crosses graphs. What a `((id))` or a `((file:id))` names need not exist.
4. Trees are sound: no cycles, and sibling positions are unique.
5. Every write is one transaction, except adding a file (see *Files*). A crash leaves the old state or the new state, never half.
6. Every stored page name is valid (see *References: how pages come to exist*), its key is the key of that name, and the journal flag follows the name: set for a date name, and only for one.
7. Every name a block references has a page, found by key.
8. No two blocks of a graph have the same UUID, and no two files.
9. The parts of every file in the list are numbered without a gap, and add up to its size.

How this is checked:
- An integrity check re-reads the whole graph from scratch and verifies rules 1–4 and 6–9.
- Debug builds run it after **every** write of pages or blocks (save, leaving a page, rename, merge, import) and stop at once if a rule is broken.
- Tests run hundreds of random sequences of edits, renames, merges and reference changes, checking after each step.
- Another test types, joins, pastes and undoes at random in the app with the real backend. It compares every block and its id on screen with the database at each random pause that waits for the save, at the end, and after undoing and redoing everything.

---

## Import: bringing a Logseq graph in

(How to use it: the manual, *Import from Logseq*.)

Only Logseq's file-graph *Export graph → EDN* is read (a file that starts `{:version 1 :blocks …}`). DB-graph exports (the newer, database-based Logseq) have another shape and are refused with a message. Another format would need its own reader and a way to choose it.

### Three steps, three crates
```
file text ──lv-edn──▶ EDN value ──lv-import──▶ pages (name + blocks) ──lv-store──▶ new graph
```
- **`lv-edn`** reads EDN, the data format Logseq exports. Our own reader, no dependencies. It keeps `#uuid "…"` and `#inst "…"` as written without checking them, so a broken one can't make an import fail. Nesting is limited to 1,024 levels and the reader is a loop, not recursion, so a hostile file gives an error, not a crash.
- **`lv-import`** turns Logseq's shape into the *common shape*: a list of pages, each a name and blocks, as the editor would store them. It is pure: text in, pages out. For each link to a file it asks the app for an id, and the app looks in the folder `assets` beside the export.
- **`lv-store`** writes the common shape, and reads and stores the files. It knows nothing about Logseq.

### What becomes what
| In Logseq | In log-vault | Why |
|---|---|---|
| Journal `Dec 6th, 2026` (or any Logseq date format) | Journal `2026-12-06` | Journals here are always named by the date. |
| `[[Dec 5th, 2026]]` | `[[2026-12-05]]` | References follow the page. |
| Pages `Rust` and `rust`, `[[RUST]]` | One page, named as first written in the file; every reference rewritten to it | Names ignore case in both. The rewrite gives one spelling everywhere. |
| Pages `Notes` and `notes` | One page: the first one's blocks, then the second's | Same reason. |
| A block's properties, exported as `{:owner #{"Rishav"} :year "2026"}` | Lines `owner:: [[Rishav]]` and `year:: 2026` at the end of the block | Logseq exports properties apart from the text. Written back as text, nothing is lost. Values exported as a set were page references in Logseq, so they are here too. Logseq's own `id` and `collapsed` are left out. |
| Page properties | A first block holding those lines | |
| `#tag`, `#[[multi word]]` | The same text, and a link | Tags are links, so they follow the renames above: `#RUST` becomes `#rust` when `rust` was written first, `#[[Dec 4th, 2026]]` becomes `#[[2026-12-04]]`. Each keeps its form. |
| `TODO`, `LATER`, `DOING`, `DONE` at the start of a block | The same text, and a task | Both apps write a state this way (see *Tasks*). |
| `NOW` at the start of a block | `DOING` | It is Logseq's other word for the same state. |
| A block's id, `:block/id` | The same id | Block references point at it. If a file has one id twice, the first block keeps it. A missing or broken id is replaced by a new one. |
| `((block id))` | The same text, and a block reference | See *Block references*. A reference to an empty block that was dropped points at nothing. |
| `[text](((block id)))`, `[text]([[Page]])` | `[text]((block id))`, `[text]((Page))` | The same link in our form (see *Links with their own text*). One whose page name doesn't fit that form stays as written: plain text and a page link. |
| `![text](../assets/tree_1798530634613_0.jpg)`, or without the `!` | `[text]((file:id))`, and the file `tree.jpg` is stored | In Logseq a file is a path; here it is a thing of its own (see *Files*). The time and number Logseq added to the name are taken off. A text that can't be one here (with `[` or `]`), or none, leaves `((file:id))`. The size of an image, `{:height 300, :width 400}`, is left out. |
| A link to a file that is not in the folder `assets` | The same text | The message then ends `, 1 file not found`. |
| `WAITING`, `CANCELED`, `SCHEDULED:` | The same text | log-vault doesn't understand these yet. |
| Empty blocks without children | Dropped | Logseq leaves many behind. |
| Page name that is not allowed here (`[[`, `]]`, `[` first, `]` last), also inside a property value | Its `[` `]` become `(` `)`; a line break becomes a space | A name that is allowed, such as `a]b`, is kept as written. |
| A page with no name entry at all | Left out; the message then ends `, 2 pages skipped (no name)` | There is no name to keep it under. |
| A page with an empty name | `Untitled`, `Untitled (2)`, … | Skipping names the export already uses. |
| A page referenced but never written | Exists while something references it | The normal page rule. |

`[[…]]` inside code is never touched, as everywhere else.

### How journals are found
The export doesn't say which date format Logseq used. So every name (pages and references) is tried against each of 27 Logseq journal title formats. A name matches a format only if it is a real date **and** printing that date in the format gives the name back, ignoring letter case. So `Dec 6th` (no year) or `Mon, 06-12-2026` (it was a Sunday) are not journals.

The **one** format with the most matching names wins, and only names in that format become journals. One format per file, because `03-04-2026` could be March 4 or April 3: if the file also has `13-04-2026`, it must be day-month. A tie goes to the first format in the code's list. Names already in `YYYY-MM-DD` are journals anyway.

Month and day names are English only; journals titled in another language become normal pages.

### Why imported text goes through the editor's format
Logseq allows a block's text to contain a line starting with `- `. In log-vault's text form that line starts a new block. Stored as it is, such a block would silently split the first time you edited the page. So each page is turned into text and parsed back before it is stored: **opening and saving an imported page changes nothing**.

### Why a new graph, in one transaction
- Import never writes into a graph that has pages, so it can't damage anything.
- Into an existing database, a name in use is refused on the form, before anything is written.
- With no database yet, the export is read *before* the database is created. A file that can't be imported creates nothing.
- Into an existing database, the whole import is one transaction, like every write. If anything fails, the database is exactly as before: it opens, and a message says `Import failed: …`.
- The files are in that transaction too. So an import with many big files needs up to twice their size on the disk while it runs, and never leaves half of them behind.
- Each file is stored once, however many blocks link to it. Two files with the same contents stay two: an import asks nothing.
- A file counts as added on the day it was last changed, so an import makes no file fresh (see *Heat*).
- The import reads the export file and the files it links to, and writes nothing else outside the database. A path that leads out of `assets` is not followed.

---

## Search

How to use it: `docs/manual.md`, *Search*.

### What is searched, and how
- **Page names** are matched without an index: there are far fewer names than blocks. A name matches if it holds every word typed, in any order and any case. Order: the name itself, names that start with what was typed, names that hold it as typed, the rest; shorter first.
- **Journals** have no words in their name, so the date is read as words: `2026-11-03` also answers to `november`, `nov`, `tuesday`, `3`, `3rd` and `2026-11`. Every word typed must fit: the date, month or weekday starts with it, or it is the day's number. Nothing is stored for this. A journal with no block is not found.
- **Block text** goes through the search index. Every word of 3 or more characters is looked up there; shorter words then narrow the result by plain comparison.
- **The index is always read first,** then only the blocks it found. The query fixes that order: left to itself, SQLite went through every block and asked the index about each, 18 seconds instead of 1 ms in a graph of 55,000 blocks.
- **No search syntax:** each word is quoted before it reaches the index.
- **File names** are matched without an index, as page names are. A block is found if one of its files has every word in its name, in any order. At least one word needs 3 characters here too. In a file name, only English letters match in any case.
- **Order of text results:** blocks found by the name of a file, the last added first; then blocks holding the words as typed, side by side; then the index's own ranking; a tie goes to journals, newest first.

### Results a few at a time
3 pages and 5 text results are shown. The backend looks up one more of each, only to know whether a `↓ more` row is needed. `Enter` on that row asks for a longer list; the choice moves to the first new result.

### Typing never waits
Each query goes to the database worker with a number. An answer with an older number than the newest query is dropped, so a slow answer for `cof` never replaces the results for `coffee`.

### How a text result is shown
The page name on one row (cut with `…`, never wrapped), then up to 3 rows of the block. A longer block is cut so the row with the **first match** is among them, with `…` where text was left out. Line breaks in the block show as spaces.

### The box in the margin
Every result starts 6 columns in. That margin is empty except beside the chosen result, where it holds a `▶`. Beside a text result the `▶` is in a narrow box as tall as the result; a result of one row (a page name, a `↓ more` row) has no box. The box is in the margin, not around the text, so nothing moves when the choice moves.

### Opening a text result
The cursor goes to the block's first match. If the block was deleted in between, the page opens as usual.

## Suggestions while typing a link

How to use it: `docs/manual.md`, *Suggestions while typing a link*.

After a typed character, Backspace or Delete, the editor asks for the link being typed at the cursor. The answer comes from the same code that finds links (`typed_link` beside `ref_spans` in `lv-core`), so suggestions open exactly where a link can be:
- a `[[` with no `]]` between it and the cursor is a link being typed (`#[[` is a tag in that form); of two, the inner one;
- otherwise a `#` that starts a tag, with the cursor right at the end of its name, is a tag being typed. After `#tag.` or `#tag ` the tag has ended and nothing is suggested. After `#a#` the second tag is;
- a `((` with no `))` between it and the cursor is a block reference being typed; of two, the inner one. In an open `[[` it is part of the page name, and right after a `#name` part of the tag. A `[[` in it is typed first, and a `#` in it is one of the words;
- inside a fenced code block or closed inline code, nothing is. After a single `` ` `` links work, so suggestions do too.

**Pages.** For `[[` and `#`, the name so far is sent to the database worker (numbered, like search queries) and up to 6 matching page names come back. With no name yet, the list is the pages opened last in this session, without a lookup.

**Blocks.** For `((`, blocks that have every word typed after it, in any order. Each row is the first line of the block and, dim, its page.

| Typed after `((` | Searched | Order |
|---|---|---|
| a word of 3 or more characters | every block, through the search index (see *What is searched, and how*) | best match first |
| nothing, or only shorter words | only hot blocks | hottest first |

- In the second case a dim last row says `Type 3 letters to search all blocks`. If no hot block fits, that row is all there is. It can't be chosen: `Enter` makes a new block as always, and `Esc` closes the box.
- The block you are typing in is not offered.
- When every block was searched and none fits, there is no list, so `Enter` makes a new block as always.
- The chosen block shows its text at once, before the save.

**Both.** For `[text]((`, pages and blocks. Page names come first, marked `page`: 3 of 6 rows, or more when there are fewer than 3 blocks. With nothing typed, they are the pages opened last (in the Mac app, the recent pages) and the hottest blocks. There is no `+ New page` row: type the name and close it with `))`. The hint row is as for blocks. `[text]((file:` offers files.

**Files.** For `((file:`, files whose name has every word typed after it, in any order and any case. Each row is the name and, dim, the day the file was added.

- There are few files, so all of them are compared, from the first letter on. There is no hint row.
- Names that hold the words as typed come first, then the hottest (see *Heat*), then the file added last. With nothing typed, that is simply the hottest files. One without heat can be offered too, last.
- When no file fits, there is no list.

### Heat: which blocks come first
The search index can't look up 1 or 2 characters, so without a longer word only **hot** blocks are offered.

**Heat = links + freshness.** Links: how many blocks point at the block, from the reference index; one that points at it twice counts once. If the same export was imported into two graphs, the links in both count; the blocks offered are always from the open graph. Freshness: how long ago its text was last edited:

| Last edited | Freshness |
|---|---|
| within 1 day | 3 |
| within 7 days | 2 |
| within 30 days | 1 |
| longer ago, or never | 0 |

- **Added, not multiplied.** A block with many links stays hot however old it is.
- **The same heat:** the block edited last comes first, then the one made last.
- **No heat, no offer.** An import is not an edit, so in a graph just imported only blocks that others point at are hot.
- **An edit** is new text in log-vault. Moving a block within its page and renaming a page are not.
- **A file has heat too:** the blocks that point at it, plus the freshness of the day it was added.
- **It limits the search.** Only the 500 most linked blocks and the 500 edited last are compared with what you typed, each found through an index: about 7 ms in a graph of 55,000 blocks with 10,000 references.

### Choosing a suggestion
- When there is a row to choose, `Enter` or `Tab` replaces what was typed of the link, from its `[[`, `#`, `((` or `((file:` to the cursor, with the whole link. A `]]` or `))` right after the cursor is replaced too. This is one undo step.
- A tag is written `#name` only if that reads back as the same name; otherwise `#[[name]]`.
- A link written with `+ New page` creates its page on save, as any typed link does, unless a page with that name in another case exists; then it links to that page.
- A click and a paste close the list.

## EDIT and NAV

(How to use them: the manual, *Editor* and *Moving around (NAV mode)*.)

`Esc` is the only key that switches both ways between EDIT and NAV.

### Keys pressed while a page opens
The open page is saved first, so opening a page takes a moment. Typing goes on meanwhile:

- **Keys and pasted text wait** and are used, in order, on the page that opens. So `Ctrl-O` and then text writes on the page you go back to, and five fast `↓` are five days. `Ctrl-Q` waits too, so what was typed before it is saved.
- **If the page does not open, they are dropped:** the save failed, a name was refused, or a question came up. They were meant for another page, and a `y` typed too early must not answer a question you haven't seen.
- **At the end of the pages list** `↓` opens nothing. That is no refusal, and the keys after it are used.
- **Mouse clicks are dropped.** What you clicked on is no longer there.
- **During an import** all input is ignored but `Ctrl-Q`.

### The bottom bar and messages
```
                                                         ┌─────────────┐
                                                         │ ⠋ Renaming… │
                                                         └─────────────┘
 NAV │ Yoga │ ↑↓ choose a day · Enter edit     │ f search │ h shortcuts
```
- **The bar has up to four parts,** with lines between them: the mode (`EDIT`, `NAV`, or `GRAPHS` in the graphs list), the graph, the next steps, and the search with the key for the main shortcuts. Under a popup, the search screen or the files list only the mode and the graph are shown.
- **The next steps are up to three keys for where you are:** in the journals `↑↓ choose a day · Enter edit`, in the page `Enter edit · ←→ lists`, while you write `Enter new block · Esc move around`.
- **How to search is shown in EDIT, NAV and the graphs list,** but not while a graph name is typed.
- **`h` opens the main shortcuts of the mode** in place of the next steps, in NAV and in the graphs list.
- **The open bar takes rows from the page and the lists,** fewer on a short screen. The most used shortcuts come first. What doesn't fit is left out, and `…` says so where it has room.
- **What comes and goes is in a box above the bar:** a message on up to 3 rows, the spinner with what it is waiting for, or both. So a message never hides the mode or the graph.
- **The spinner waits 0.3 seconds.** Saving is quicker than that, and would make the box flash each time you pause.
- **The box moves to the top of the screen** when the row you type in (in EDIT, or a graph name) is under it, and would not be under it at the top. The list of suggestions and the popups are drawn over the box. A click on it does nothing.
