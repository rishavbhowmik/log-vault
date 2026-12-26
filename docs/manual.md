# Manual

## Start
`log-vault` uses one file: `~/.local/share/log-vault/log-vault.db` (or `$XDG_DATA_HOME/log-vault/log-vault.db`). The screen always shows it.

**First time** (no file yet): Create database.
1. Type a password (8+ characters), `Enter`, the same again, `Enter`, and a name for your first graph.
2. `Enter`. The file is created and the editor opens on today's journal.

There is no way to recover a forgotten password.

**After that**: Open database.
1. Type the password, `Enter`. The spinner shows "Unlocking database…".
2. The editor opens on today's journal, in the graph you used last.

Wrong password: the error shows, the password is cleared. Type it again.

| Key | Action |
|---|---|
| `Tab` / `Shift-Tab`, or `↓` / `↑` | next / previous field |
| `Enter` | the first field that is still empty; when all are filled, open / create |
| `Ctrl-Q` | quit |

A different file: `log-vault <path>`. Its folder must exist.

## Import from Logseq
1. In Logseq: `…` menu → *Export graph* → **EDN**. You get one `.edn` file.
2. Run `log-vault --import <file.edn>`. The form has a **Graph** field holding the file's name; change it to name the graph as you like. The line below says what will happen, e.g. `Import  ~/notes.edn → new graph "notes"`.
3. Type your password, `Enter`. The spinner shows "Importing…", then the new graph opens and the status bar says e.g. `Imported 312 pages, 4,210 blocks into "notes"`.

- **No database yet:** the form is the usual create form (password, confirm, graph). The import becomes the database's first and only graph, under the name in *Graph*.
- **A database exists:** the form asks for the password and the graph name. The import always goes into a **new graph**; your other graphs are not touched. A name another graph has is refused (`That name is already used`): type another one and the password again.
- Logseq journals (`Dec 6th, 2026`) become log-vault journals (`2026-12-06`), and references to them follow.
- Logseq tasks stay tasks: `TODO buy milk` comes in as it is. `NOW` becomes `DOING`.
- A file that can't be read: the program says why and ends, before it asks for the password.
- A file that can't be converted: nothing is written, and the message says why. A new database is not created; an existing one opens as it was.
- If storing the pages fails after that, none of them are kept and the status bar says `Import failed: …`. A database that was just being created stays, with its first graph empty.
- The `.edn` file is not encrypted. Delete it when you are done.
- A database at another place: `log-vault --import <file.edn> <path>`.

Only exports from Logseq file graphs work for now. What exactly is converted: `docs/concepts.md`, *Import*.

## Editor
Left: journals, one row per day, from today back (days with nothing written are dim). Middle: the open page. Right: how many tasks are in each state, and below that all other pages, A→Z, each name after a `#`. Bottom: mode, keys, what is running in the background, and the graph you are in.

`Esc` switches between writing (EDIT) and moving around (NAV). That is the only mode key. In NAV the arrow keys take you anywhere.

### Writing (EDIT mode)
Each block is a row you type into. The `- ` in front is drawn for you: don't type it.

| Key | Action |
|---|---|
| `Enter` | a new block below |
| `Shift+Enter` | a new line in the same block (also `Alt+Enter` or `Ctrl-J`, if your terminal can't tell `Shift+Enter` from `Enter`) |
| `Tab` / `Shift+Tab` | the block and its children one level deeper / back |
| `Backspace` at the start of a block | join it to the block above |
| `Delete` at the end of a block | join the block below to it |
| `Ctrl-Z` / `Ctrl-R` | undo / redo, for the whole page. On a Mac also `Cmd+Z` / `Cmd+Shift+Z`, if your terminal sends them (see *Cmd+Z on a Mac*) |
| `Ctrl-T` | the block's next task state (see *Tasks*). Also `Cmd+Enter`, if your terminal sends it |
| `Home` / `End` (`Ctrl-A` / `Ctrl-E`) | start / end of the row on screen |
| `PageUp` / `PageDown` | the cursor a screenful up / down |
| `Ctrl-K` | delete to the end of the line |
| `Shift` + arrows | select, inside one block; `Ctrl-C` copy, `Ctrl-X` cut, `Ctrl-Y` paste |
| `Ctrl-C` with nothing selected | copy a reference to this block, `((id))`. `Ctrl-Y` pastes it |
| `Ctrl-]` (also `Ctrl-5`) | choose one of the block's links to open (see *Links to pages and blocks*) |
| `Ctrl-O` | back to the previous page |
| `Ctrl-B` | open the block with the cursor alone (see *Block view*) |
| `Esc` | NAV mode |
| `Ctrl-F` | full screen on / off |
| `Ctrl-Q` | save and quit |

- It saves by itself shortly after you stop typing, when you change page, and when you quit.
- Typing `[[Name]]` or `#Name` creates the page *Name* and links the block to it. A name with spaces as a tag: `#[[Rust book]]`.
- Typing `- ` at the start of a line inside a block makes that line a new block.
- Pasting from your terminal puts the lines into the block you are in. From the first pasted line that starts with `- `, the rest becomes blocks.
- Empty blocks at the end of a page are not kept.
- A journal opens with the cursor in a new block at its end. A page you have already visited opens where you left it.
- Undo is kept per page until you quit, also when you go to another page and come back. If the page was changed from somewhere else in between, its undo steps are dropped and the status bar says so.

Every rule (what `Tab` does to the blocks below, how joins and pastes work, what one undo step is): `docs/concepts.md`, *The editor, in detail*.

### Tasks
A block is a task when it starts with `LATER`, `TODO`, `DOING` or `DONE`, or links to one of them: `TODO buy milk`, `buy milk #TODO`, `[[TODO]]`.

- **`Ctrl-T`** moves the block on: nothing → `TODO` → `DOING` → `DONE` → nothing. `LATER` you type yourself; from there the key goes to `DOING`.
- The plain word counts only as the first word of a block, in capitals. With `#` or `[[ ]]` it can be anywhere, in any case.
- The **Tasks** box above the pages shows how many blocks each state has. Open a state to see them all, each in its own box: change them right there.
- A `DONE` block is dim, except while you write in it.
- The four pages can't be renamed. On a short screen the box is not shown.
- Turn it off on the options screen, *Task tracking*. The words and pages stay.

### Suggestions while typing a link
Type `[[` or `#` and a small list of page names opens under the cursor. It narrows as you type the name.

| Key | Action |
|---|---|
| `↑` / `↓` | choose |
| `Enter` or `Tab` | write the chosen link: `[[Alice]]`, `#Alice`, or `#[[Alicia Keys]]` for a tag with spaces |
| `Esc` | close the list; what you typed stays. A second `Esc` leaves EDIT |
| anything else | keeps typing |

- Up to 6 names: those that start with what you typed first, shorter names first, then journals.
- **`+ New page`** is always last: it keeps exactly what you typed (and closes `[[name` with `]]`).
- With no name typed yet, the list shows the pages you opened last.
- While the list is open, `Enter` chooses. It does not start a new block.

### Links to pages and blocks
`[[Name]]` and `#Name` link to a page. `((id))` links to one block, on any page of the graph.

- **To link to a block,** type `((`. A list opens with up to 6 blocks, each with its page: those that are linked most or were edited last. Type words of the block to narrow it. From 3 letters on, all blocks are searched. `↑` `↓` choose, `Enter` or `Tab` writes the link, `Esc` closes the list.
- **Or copy it from the block:** put the cursor in it, `Ctrl-C` with nothing selected, then `Ctrl-Y` where you want the link.
- It is shown as the first line of that block, underlined, in the space `((id))` takes. While you write in the block you see `((id))`; `Esc` turns it back into text.
- If that block is deleted, `((id))` is shown dim.

A web address, `https://…`, is a link too.

**To open a link,** right-click it, or press `Ctrl-]` anywhere in the block. A box shows the links of the block, with up to 3 rows of a linked block:

| Key | Action |
|---|---|
| `↑` / `↓`, or the wheel | choose. The link you clicked, or the one under the cursor, is chosen at the start |
| `Enter`, or a click on it | open it: a page, a block alone (see *Block view*), or your browser |
| `Esc`, or a click outside | stay |

`Ctrl-O` goes back.

### Linked references
A page is a stack of boxes: first the page's own blocks, then one box for every block elsewhere that references it, titled with its source page.
- A linked block that is nested under other blocks shows those blocks above it, dim, one row each. They are there to read: the cursor skips them.
- `↓` on the last line of a box moves into the next box. `↑` on the first line moves back.
- Edit one, and the source page (e.g. the journal) changes.
- Empty one and leave the page: the block is deleted from its source page. Until then the empty box stays, and undo brings the text back.

### Block view
One block alone: the block and the blocks under it, to edit, with the blocks above it dim on top. The rest of its page is not shown.

| You do | What happens |
|---|---|
| `Ctrl-B` in EDIT, or a click on a block's `- ` | that block opens alone |
| a click on a dim row above a block | the block of that row opens alone |
| `u` in NAV | one level out: the parent block. From a top-level block: the whole page |
| a click on the box's title | the whole page, with the cursor in that block |
| `Ctrl-O` in EDIT | back to where you opened the first block view |

- What you change is saved into the block's page, as in a linked reference.
- Empty the block and leave: it is deleted from its page.
- An empty block can't be opened.

### Hierarchy
A `/` in a page name puts the page under another: `[[Projects/log-vault]]` is under *Projects*. Each part must have something in it and no spaces at its ends, so `a / b` is one plain name.
- A page with pages under it shows them in a **Hierarchy** list, below its own text. In NAV, `↓` walks into the list and `Enter` opens the selected row. A click opens a row too.
- A page under another shows the way up in its title: `Projects / log-vault`. Click a part to open it, or press `u` in NAV for the parent.
- A parent needs no text of its own. Open it and you see the list; it is kept as a page only if you write in it.

Names ignore case: `[[Rust]]` and `[[rust]]` are one page, named as it was first written.

### Moving around (NAV mode)
The screen has three columns: journals, the page, pages. `Esc` starts you in the page.

| Key | Action |
|---|---|
| `←` / `→` | the column to the left / right |
| `↑` / `↓` in journals | the day after / before. It opens as you move, written or not |
| `↑` / `↓` in pages | the page above / below. It opens as you move |
| `↑` on the first page | into the Tasks box. `↓` on DONE goes back to the pages |
| `↑` / `↓` in the Tasks box | the state above / below. It opens as you move |
| `↑` / `↓` in the page | the box above / below (own text, the rows of the hierarchy list, then each linked reference) |
| `PageUp` / `PageDown` | a screenful at a time, in journals and pages |
| `Enter` or `Esc` | write, in the selected page and box |
| `f` | search (the key can be changed) |
| `r` | rename the open page (not journals) |
| `u` | the page this one is under (`a/b` → `a`). If there is none, the status bar says so. In a block view: one level out |
| `g` | graphs list |
| `o` | options |
| `Ctrl-F` | full screen on / off |

**Writing on a past day:** `Esc`, `←`, `↓` until you reach the day, `Enter`, write. A day you leave empty is not kept.

The lists only load the rows you can see, however many journals and pages there are. Every one can still be reached with the arrows.

### Search
`f` in NAV mode. It searches the graph you are in: page names, and the text of every block. Results update as you type.

| Key | Action |
|---|---|
| typing | the query |
| `↑` / `↓` | choose a result. The box in the left margin marks it |
| `Enter` on a page | open it |
| `Enter` on a text result | open its page, in EDIT, with the cursor at the match |
| `Enter` on `↓ more pages` / `↓ more text` | show 3 more pages / 5 more text results |
| `Esc` | close |

- **Pages:** names that contain every word you typed, anywhere in the name and in any order: `amazon` and `amazon orders` both find *Orders from amazon*. The name itself comes first, then names that start with what you typed.
- **Journals** are found by their date, as written or in words: `2026-11-03`, `2026-11`, `nov 3`, `3 nov`, `november`, `tue`. Only journals with text.
- **Text:** blocks that contain every word you typed, in any order and any case. Parts of words count: `ffee` finds `coffee`. Blocks with the words side by side come first.
- Text search needs a word of 3 or more letters. With fewer, only page names are searched.
- Up to 3 rows of each block are shown, around the first match. What matches is highlighted.
- Typos are not matched: `Alcie` does not find `Alice`.

### Graphs list
| Key | Action |
|---|---|
| `↑` / `↓` | select |
| `Enter` | open the graph on today's journal |
| `Enter` on *+ New graph* | type a name, `Enter` to create it, `Esc` to cancel |
| `r` | rename the selected graph: change the name, `Enter` to keep it, `Esc` to cancel |
| `Esc` | back to journals |

### Rename and merge
1. Open the page, `Esc`, then `r`.
2. Type the new name, `Enter`. Every link to the page in the graph changes too, whatever its case, and each keeps its form: `[[old name]]` stays a `[[ ]]` link, `#old` stays a tag.
   - The pages under it are renamed with it: *a* to *z* makes *a/b* into *z/b*, with their links. The message says how many (`Renamed 4 pages`).
   - Changing only the case (*Rust* to *rust*) is fine.
3. If the name already exists, you are asked to merge: `y` moves this page's blocks to the end of that page; `n` cancels. If pages under it land on existing pages too, you are asked once for all of them.

Not allowed: renaming a journal or a task state (*LATER*, *TODO*, *DOING*, *DONE*), renaming to a date, an empty name, a name that holds `[[` or `]]` or starts with `[` or ends with `]`, the name the page already has (`That is the current name`), and a name the pages under it could not keep, such as one ending in `/` (`Pages under it can't keep that name`). A single `[` or `]` inside a name is fine. Spaces at the ends of the name are dropped.

### When pages disappear
A page with no text of its own and no references left is removed. The status bar says so: `Removed page "Alice": no content, no references`. The page you are on is only checked when you leave it. A page you made and emptied again in the same visit goes without a message; so does an empty journal.

### Mouse
- Click a field to type in it.
- Click a journal, a page or a task state to open it. In the graphs list, click a graph to open it, or *+ New graph* to name a new one.
- Click in the text to put the cursor there, on a link too. Right-click a link to open it (see *Links to pages and blocks*).
- If your terminal keeps the right click for itself, turn on *Left click asks to open* on the options screen.
- Click a block's `- `, or a dim row above a linked block, to open that block alone. Click the title of a linked reference to open the page it is on.
- Click a row of the hierarchy list, or a part of a title like `a / b / c`, to open that page.
- The wheel scrolls what is under the pointer.
- Dragging selects nothing, so no text gets to the system clipboard by accident. Select with `Shift` + arrows.

### Options
`o` in NAV mode. `↑` `↓` select a setting, `←` `→`, `Enter` or `Space` change it, `Esc` closes. For all keys but search: `Enter`, then press the new key: Ctrl, Alt or Cmd with a letter or `]`. Cmd can have Shift too. For the search key: `Enter`, then one plain letter.

A change works at once and is written to the config file at once. Your comments and layout in that file are kept.

## Config file
`~/.config/log-vault/config.toml`, or `$XDG_CONFIG_HOME/log-vault/config.toml` (optional). Everything here can also be set on the options screen, except `#rrggbb` colours.
```toml
[layout]
editor_width_percent = 66     # 20 to 90: the page's share of the room beside the journals

[wrap]
blocks = true                 # long blocks continue on the next row
focused_block = true          # the block you are typing in
titles = false                # long page names in box titles
pages_list = false            # long names in the pages list

[tasks]
enabled = true                # the Tasks box and the task key

[mouse]
left_click_asks = false       # true: a left click on a link asks to open it, like a right click

[keys]
undo = "ctrl-z"               # "ctrl-<letter>", "alt-<letter>", "cmd-<letter>" or "cmd-shift-<letter>"
redo = "ctrl-r"
copy = "ctrl-c"               # the selection, or a reference to the block
cut = "ctrl-x"
paste = "ctrl-y"
task = "ctrl-t"               # the block's next task state
open_link = "ctrl-]"          # the link in the block, or a list of its links
open_block = "ctrl-b"         # the block alone
back = "ctrl-o"               # the previous page
search = "f"                  # one letter, pressed in NAV mode. Not r, g, o or u

[theme]
accent = "cyan"               # color names or "#rrggbb"
border = "darkgray"
error  = "red"
```
- Text that is not wrapped is cut with `…`. The block you are typing in scrolls sideways instead.
- Every action in `[keys]` needs its own key. With Ctrl, letters that do something else (like `q`, `f`, `k`) can't be used.
- A mistake in the file: defaults are used and a one-line warning is shown. The options screen writes to such a file only if the change corrects the mistake: a new value in place of the wrong one. Any other change applies until you quit, and the file has to be fixed first.

### Cmd+Z on a Mac
`Cmd+Z` undoes and `Cmd+Shift+Z` redoes, on top of the keys set in `[keys]`. Nothing to set up in log-vault.

It only works when your terminal passes Cmd keys on to the app, and many don't:

| Terminal | `Cmd+Z` reaches log-vault |
|---|---|
| Alacritty | No (tried) |
| macOS Terminal | No (tried) |
| iTerm2 | Not tried. It uses `Cmd+Z` for its own menu, so probably not |
| kitty, Ghostty, WezTerm | Not tried. They have the newer key reports that can carry Cmd |

- **In a terminal that does send Cmd keys,** nothing needs setting up. You can also make a Cmd key the set key: on the options screen (`Enter` on *Undo key*, then press it), or `undo = "cmd-z"` in the file.
- **In one that doesn't,** use `Ctrl-Z` / `Ctrl-R`, or tell the terminal to send Ctrl-Z for `Cmd+Z` (below). On the options screen, pressing a Cmd key does nothing there: the key never arrives.
- **To see what your terminal sends:** run `log-vault --keys` and press the key. It prints every key that arrives and opens no database. If nothing is printed for `Cmd+Z`, the terminal keeps that key for itself.

Making the terminal send Ctrl-Z for `Cmd+Z` (written from the terminals' docs, not tried):
- **iTerm2:** Settings → Keys → Key Bindings → `+`. Shortcut `⌘Z`, action *Send Hex Code*, value `0x1a`. For redo: `⇧⌘Z`, value `0x12`.
- **Alacritty** (`alacritty.toml`):
  ```toml
  [[keyboard.bindings]]
  key = "Z"
  mods = "Command"
  chars = "\u001a"

  [[keyboard.bindings]]
  key = "Z"
  mods = "Command|Shift"
  chars = "\u0012"
  ```

**`Cmd+Enter`** (the next task state) also depends on the terminal, and is not tried in any of them. Many use it for their own windows, such as full screen. `log-vault --keys` shows whether it arrives. If it doesn't, use `Ctrl-T`, or make the terminal send Ctrl-T for it in the same way: hex code `0x14` in iTerm2, `chars = "\u0014"` for the key `Return` in Alacritty. A terminal that sends it as a plain `Enter` starts a new block.

## If something goes wrong
| You see | Meaning |
|---|---|
| `Wrong password, or not a log-vault database` | The file can't be decrypted with that password. |
| `Enter a name` | A page or graph name was left empty. |
| `Names can't hold [[ or ]], or start with [ or end with ]` | A page name that could not be written as a link. `a]b` is fine; `a]` is not. |
| `This database was made by an older log-vault. Create a new one and import again.` | The file was made for older rules. It is not changed. Move it aside, create a new database, and import your Logseq export again. |
| `Can't open the browser: …` | The system's command for it failed: `open` on a Mac, `xdg-open` on Linux. |
| `An empty block can't be opened` | `Ctrl-B` or a click on `- `, on a block with no text. |
| `Task tracking is off` | You pressed the task key while *Task tracking* is off. Turn it on in the options (`o` in NAV). |
| `A task state can't be renamed` | *LATER*, *TODO*, *DOING* and *DONE* keep their names. |
| `That folder doesn't exist` | Only with `log-vault <path>`: create the folder first. |
| `Couldn't save: …` | A save failed, e.g. because the disk is full. Your text is still on the screen, and the app stays on this page until it is saved. Each time you pause after typing, or try to leave, it tries again. |
| `Couldn't save: … Ctrl-Q again quits without saving` | Saving failed while quitting. Press `Ctrl-Q` again to leave anyway (the unsaved text is lost), or any other key to stay. |
| `Import failed: …` | The import file was read, but its pages could not be stored. None of them are kept. |
| `Can't read <file>: …` | The import file is missing or can't be opened. On macOS, terminal apps may be blocked from Downloads, Desktop and Documents: move the file, or allow your terminal in System Settings → Privacy & Security → Files and Folders. |
| `Not EDN: line 3, column 7: …` | The import file is damaged or isn't an EDN file. |
| `This is a Logseq DB-graph export…` | The export comes from a database-based Logseq graph. Not supported yet. |
| `Not a Logseq EDN export` | It is EDN, but not Logseq's *Export graph → EDN* file. |
| `the background worker stopped` (app exits) | An internal error. Your last saved text is safe in the database. |
