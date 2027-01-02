# Manual

## Start
`log-vault` uses one file: `~/.local/share/log-vault/log-vault.db` (or `$XDG_DATA_HOME/log-vault/log-vault.db`). The start screen shows it. The Mac app (`docs/manual-gui.md`) uses the same file; only one of the two can have it open.

**First time** (no file yet): Create database.
1. Type a password (8+ characters), `Enter`, the same again, `Enter`, and a name for your first graph.
2. `Enter`. The file is created and the editor opens on today's journal.

There is no way to recover a forgotten password.

**After that**: Open database. Type the password, `Enter`. The spinner shows "Unlocking database…", then the editor opens on today's journal, in the graph you used last.

Wrong password: the error shows and the password is cleared. Type it again.

| Key | Action |
|---|---|
| `Tab` / `Shift-Tab`, or `↓` / `↑` | next / previous field |
| `Enter` | the first field that is still empty; when all are filled, open / create |
| `Ctrl-Q` | quit |

A different file: `log-vault <path>`. Its folder must exist.

## Import from Logseq
1. In Logseq: `…` menu → *Export graph* → **EDN**. You get one `.edn` file.
2. Run `log-vault --import <file.edn>`. The **Graph** field holds the file's name without `.edn`; change it to name the graph as you like. The line below says what will happen, e.g. `Import    ~/notes.edn → new graph "notes"`.
3. Type your password, `Enter`. The spinner shows "Importing…", then the new graph opens and a message says e.g. `Imported 312 pages, 4,210 blocks into "notes"`.

- **No database yet:** the usual create form (password, confirm, graph). The import becomes the database's first and only graph.
- **A database exists:** the form asks for the password and the graph name. The import always goes into a **new graph**; your other graphs are not touched. A name another graph has is refused (`That name is already used`): type another one and the password again.
- Logseq journals (`Dec 6th, 2026`) become log-vault journals (`2026-12-06`), and references to them follow.
- Logseq tasks stay tasks: `TODO buy milk` comes in as it is. `NOW` as the first word of a block becomes `DOING`.
- **Images and other files** come in too, if the `.edn` file is in the folder of your Logseq graph, beside the folder `assets`. Put it there before step 2. A block then shows the text of the link, or the name of the file, underlined. The message counts them: `Imported 312 pages, 4,210 blocks, 25 files into "notes"`. It ends `, 2 files not found` if some are not in `assets`; their links stay as Logseq wrote them.
- **A file that can't be read:** the program says why and ends, before it asks for the password.
- **A file that can't be converted:** nothing is written, and the message says why. A new database is not created; an existing one opens as it was.
- **Storing the pages or files fails:** none are kept, and a message says `Import failed: …`. An existing database opens as it was. A database that was just being created stays, with its first graph empty.
- The `.edn` file is not encrypted, and neither is the folder `assets`. Delete the `.edn` file when you are done; delete the folder only when you no longer use Logseq.
- **A database at another place:** `log-vault --import <file.edn> <path>`.

Only exports from Logseq file graphs work for now. What exactly is converted: `docs/concepts.md`, *Import: bringing a Logseq graph in*.

## Editor
Left: journals, one row per day, from today back; days with no text and no link to them are dim. Middle: the open page. Right: how many tasks are in each state (when task tracking is on and the window is tall enough), then all other pages, A→Z, each name after a `#`. Bottom: the mode, the graph, what you can do next, and how to search.

```
 NAV │ Yoga │ ↑↓ choose a day · Enter edit     │ f search │ h shortcuts
```
- **`h` shows the main shortcuts of the mode** in the bottom bar, on up to 3 rows, in NAV and in the graphs list. `h` again hides them. The bar stays open in EDIT and shows the shortcuts of that mode. There `h` is a letter: press `Esc` first to hide them. The bar starts closed.
- **`^` in the bar is the Ctrl key:** `^Q` is `Ctrl-Q`.
- **`Esc then f search`** is shown where `f` alone doesn't search: in EDIT and in the graphs list.
- **In a narrow window** the bar drops the next steps first, then the search. `…` in the open bar means some shortcuts are left out.
- **Messages are in a box above the bar,** for 6 seconds. If something takes longer than a moment, the box shows a spinner and what it is doing. If you type where the box would be, it is at the top of the screen, unless it would cover that row there too.

`Esc` switches between writing (EDIT) and moving around (NAV). In NAV, `Enter` also goes to EDIT, except on a row of the hierarchy list (see *Hierarchy*). In NAV the arrow keys take you anywhere.

### Writing (EDIT mode)
Each block is a row you type into. The `- ` in front is drawn for you: don't type it.

| Key | Action |
|---|---|
| `Enter` | break the block in two at the cursor: the text after it goes to a new block below. At the end, a new empty block below; at the start, a new empty block above. In a nested block that is still empty: one level up, unless another block of its level comes after it |
| `Shift+Enter` | a new line in the same block (also `Alt+Enter` or `Ctrl-J`, if your terminal can't tell `Shift+Enter` from `Enter`) |
| `Tab` / `Shift+Tab` | the block and its children one level deeper / back |
| `Backspace` at the start of a block | join it to the block above |
| `Delete` at the end of a block | join the block below to it |
| `Ctrl-Z` / `Ctrl-R` | undo / redo, for the whole page. On a Mac also `Cmd+Z` / `Cmd+Shift+Z`, if your terminal sends them (see *Cmd+Z on a Mac*) |
| `Ctrl-T` | the block's next task state (see *Tasks*). Also `Cmd+Enter`, if your terminal sends it |
| `Home` / `End` (`Ctrl-A` / `Ctrl-E`) | start / end of the row on screen |
| `PageUp` / `PageDown` (`Fn+↑` / `Fn+↓` on a Mac keyboard) | the cursor a screenful up / down |
| `Ctrl-K` | delete to the end of the line |
| `Shift` + arrows | select, inside one block; `Ctrl-C` copy, `Ctrl-X` cut, `Ctrl-Y` paste, on the app's own clipboard |
| `Ctrl-C` with nothing selected | copy a reference to this block, `((id))` |
| `Ctrl-]` (also `Ctrl-5`) | choose one of the block's links to open (see *Links to pages and blocks*) |
| `Ctrl-O` | back to the previous page |
| `Ctrl-B` | open the block with the cursor alone (see *Block view*) |
| `Esc` | NAV mode |
| `Ctrl-F` | full screen on / off |
| `Ctrl-Q` | save and quit |

- It saves by itself shortly after you stop typing, when you change page, and when you quit.
- If the terminal window is closed or the app is killed, what you typed since your last pause is lost. If the terminal is garbled after a kill, type `reset` and press `Enter`.
- Keys you press while a page is opening are used on that page. If it can't be opened, they are dropped.
- Typing `[[Name]]` or `#Name` creates the page *Name* and links the block to it. A name with spaces as a tag: `#[[Rust book]]`.
- Typing `- ` at the start of a later line of a block makes that line and the lines after it a new block below.
- Pasting from your terminal puts the lines into the block you are in. From the first pasted line that starts with `- `, the rest becomes blocks.
- Pasting or typing over selected text is two undo steps: the new text, then the removed text.
- Empty blocks at the end of a page are not kept.
- A journal opens with the cursor in a new block at its end. A page visited since the app started opens where you left it, if it and its linked references are unchanged since then.
- Undo is kept per page until you quit, also when you leave the page and come back. If the page was changed from somewhere else in between, its undo steps are dropped; undo with no steps left then says so, once.

Every rule (what `Tab` does to the blocks below, how joins and pastes work, what one undo step is): `docs/concepts.md`, *The editor, in detail*.

### Tasks
A block is a task when it starts with `LATER`, `TODO`, `DOING` or `DONE`, or links to one of them: `TODO buy milk`, `buy milk #TODO`, `[[TODO]]`.

- **`Ctrl-T`** moves the block on: nothing → `TODO` → `DOING` → `DONE` → nothing. `LATER` you type yourself; from there the key goes to `DOING`.
- The plain word counts only as the first word of a block, in capitals. With `#` or `[[ ]]` it can be anywhere, in any case.
- The **Tasks** box above the pages shows how many blocks name each state. On a short screen it is not shown.
- Open a state: its tasks from other pages are in boxes (see *Linked references*). Change them right there.
- A `DONE` block is dim, except while you write in it.
- The four state pages can't be renamed.
- Turn it off on the options screen, *Task tracking*. The words and pages stay.

### Suggestions while typing a link
Type `[[` or `#` and a small list of page names opens, under the cursor, or above it when there is no room below. In a low window it shows fewer rows. It narrows as you type the name.

| Key | Action |
|---|---|
| `↑` / `↓` | choose |
| `Enter` or `Tab` | write the chosen link: `[[Alice]]`, `#Alice`, or `#[[Alicia Keys]]` for a tag with spaces. No new block is started |
| `Esc` | close the list; what you typed stays. A second `Esc` leaves EDIT |
| a character, `Backspace`, `Delete` | keep typing; the list follows |
| any other key | works as in EDIT. The list closes, except on `Ctrl-F` |

- Up to 6 names: those that start with what you typed first, shorter names first, then journals.
- **`+ New page`** is always last: it keeps the name you typed (spaces at its ends dropped) and closes `[[name` with `]]`.
- With no name typed yet, the list shows the pages you opened last.

### Links to pages and blocks
`[[Name]]` and `#Name` link to a page. `((id))` links to one block, on any page of the graph. A web address, `https://…`, is a link too.

- **To link to a block,** type `((`. A list opens with up to 6 blocks, each with its page: blocks that are linked to, or were edited in the last 30 days. Type words of the block to narrow it. Once a word has 3 characters, all blocks are searched. The keys are those of *Suggestions while typing a link*. When only the hint row is shown, `Enter` starts a new block.
- **Or copy it:** in EDIT, `Ctrl-C` in that block with nothing selected, then `Ctrl-Y` where you want the link.
- It is shown as the first line of that block, underlined, in the space `((id))` takes. While you write in the block you see `((id))`; `Esc` turns it back into text.
- If that block is deleted, `((id))` is shown dim.
- **To give a link your own words,** write them in `[ ]` right before it: `[my teacher]((Alicia Keys))` links to a page, `[how I started]((id))` to a block. After `[text]((` a list opens with pages and blocks. Only the text is shown, underlined, until you write in that block. The text can't have `[` or `]`.
- **Files** come in with an import from Logseq, or are added in the Mac app (`docs/manual-gui.md`, *Files*). To see or delete them: *Files list*. To link to one, type `((file:`. A list opens with up to 6 files, each with the day it was added: first those that many blocks use or that were added in the last 30 days. Type any part of the name to narrow it. `[the plan]((file:` does the same for a link with your own words. Here a block shows the name of its file, underlined, in the space `((file:id))` takes. While you write in the block you see `((file:id))`. If the file was deleted, that is shown dim. The box of links doesn't list files.

**To open a link,** right-click it, or in EDIT press `Ctrl-]` anywhere in the block. A box shows the links of the block, with up to 3 rows of a linked block:

| Key | Action |
|---|---|
| `↑` / `↓`, or the wheel | choose. The link you clicked, or the one under the cursor, is chosen at the start |
| `Enter`, or a click on it | open it: a page, a block alone (see *Block view*), or your browser |
| `c`, on a web address | copy the address to the system clipboard, without opening it |
| `Esc`, or a click outside | stay |

In EDIT, `Ctrl-O` goes back.

A site you open learns that you visited. The system clipboard can be read by other programs, and some keep a history of it. Only a web address can get there; journal text can't.

### Linked references
A page is a stack of boxes: first the page's own blocks, then one box for each block on another page that references it, titled with its source page. The box holds that block and the blocks under it.
- A block under it that references the page too stays in that box. It gets no box of its own.
- A linked block that is nested under other blocks shows those blocks above it, dim, one row each. The cursor skips them.
- `↓` on the last line of a box moves into the next box. `↑` on the first line moves back.
- Edit one, and the source page changes.
- Empty one and leave the page: the block is deleted from its source page. Until then the empty box stays, and undo brings the text back.

### Block view
One block alone, to edit: the block and the blocks under it, with the blocks above it dim on top. The rest of its page is not shown.

| You do | What happens |
|---|---|
| `Ctrl-B` in EDIT, or a click on a block's `- ` | that block opens alone; an empty block does not open |
| a click on a dim row above a block | the block of that row opens alone |
| `u` in NAV | one level out: the parent block. From a top-level block: the whole page |
| a click on the box's title | the whole page, with the cursor in that block |
| `Ctrl-O` in EDIT | back to where you opened the first block view |

- Changes are saved into the block's page, as in a linked reference.
- Empty the block and leave: it is deleted from its page.
- A block that is not in the database can't be opened. A new block with no text is not stored, so `Ctrl-B` and a click on `- ` refuse a block with no text.

### Hierarchy
A `/` in a page name puts the page under another: `[[Projects/log-vault]]` is under *Projects*. Each part must have something in it and no spaces at its ends, so `a / b` is one plain name.
- A page with pages under it shows them in a **Hierarchy** list, below its own text. In NAV, `↓` walks into the list and `Enter` opens the selected row. A click opens a row too.
- A page under another shows the way up in its title: `Projects / log-vault`. Click a part to open it, or press `u` in NAV for the parent.
- A parent needs no text of its own: open it and you see the list. It is kept as a page only if you write in it or a block links to it.

Names ignore case: `[[Rust]]` and `[[rust]]` are one page, named as it was first written.

### Moving around (NAV mode)
The screen has three columns: journals, the page, pages. `Esc` starts you in the page. In journals, pages and the Tasks box, the row you move to opens.

| Key | Action |
|---|---|
| `←` / `→` | the column to the left / right |
| `↑` / `↓` in journals | the day after / before, written or not. `↑` stops at today. From a page that is not a listed day, the first press opens the top day in view |
| `↑` / `↓` in pages | the page above / below |
| `↑` on the first page | into the Tasks box. `↓` on DONE goes back to the pages |
| `↑` / `↓` in the Tasks box | the state above / below |
| `↑` / `↓` in the page | the box above / below (own text, the rows of the hierarchy list, then each linked reference) |
| `PageUp` / `PageDown` (`Fn+↑` / `Fn+↓` on a Mac keyboard) | a screenful at a time, in journals and pages |
| `Enter` or `Esc` | write, in the selected page and box. On a row of the hierarchy list, `Enter` opens that page (see *Hierarchy*) |
| `f` | search (the key can be changed) |
| `r` | rename the open page (not journals) |
| `u` | the page this one is under (`a/b` → `a`). If there is none, a message says so. In a block view: one level out |
| `g` | graphs list |
| `l` | files list |
| `o` | options |
| `h` | show / hide the shortcuts in the bottom bar |
| `Ctrl-F` | full screen on / off |

`o`, `u`, `g`, `l` and `r` do the same with Ctrl or Alt held: in NAV, `Ctrl-O` opens the options.

**Writing on a past day:** `Esc`, `←`, `↓` until you reach the day, `Enter`, write. A day you leave empty is not kept.

The lists load only the rows you can see. The arrows still reach every page, and every day up to today. A later day opens by a link, or by search once it has text.

### Search
`f` in NAV mode. It searches the graph you are in: page names and the text of every block. Results update as you type.

| Key | Action |
|---|---|
| typing | the query |
| `↑` / `↓` | choose a result. `▶` in the left margin marks it, in a box on a text result |
| `Enter` on a page | open it |
| `Enter` on a text result | open its page, in EDIT, with the cursor at the match |
| `Enter` on `↓ more pages` / `↓ more text` | show 3 more pages / 5 more text results |
| `Esc` | close |

- **Pages:** names that contain every word you typed, in any order: `amazon` and `amazon orders` both find *Orders from amazon*. The name itself comes first, then names that start with what you typed.
- **Journals** are found by their date, as written or in words: `2026-11-03`, `2026-11`, `nov 3`, `3 nov`, `november`, `tue`. Only journals with at least one block. Pages fill the list first: with 3 or more matching pages, journals come after `↓ more pages`.
- **Text:** blocks that contain every word you typed, in any order. Words of 3 or more characters match in any case. Parts of words count: `ffee` finds `coffee`. Blocks that hold the query word for word as you typed it come first. Before them come blocks with a file whose name contains every word.
- Text search needs a word of 3 or more characters. With fewer, only page names are searched.
- Up to 3 rows of each block are shown, around the first match. What matches is highlighted.
- Typos are not matched: `Alcie` does not find `Alice`.

### Graphs list
| Key | Action |
|---|---|
| `↑` / `↓` | select |
| `Enter` | open the graph on today's journal. On the graph you are in: close the list |
| `Enter` on *+ New graph* | type a name, `Enter` to create it, `Esc` to cancel |
| `r` | rename the selected graph: change the name, `Enter` to keep it, `Esc` to cancel |
| `h` | show / hide the shortcuts in the bottom bar |
| `Esc` | back to journals |

### Files list
`l` in NAV mode lists every file of the graph you are in, the last added first. Each row has its size, the day it was added, and how many blocks point at it.

| Key | Action |
|---|---|
| `↑` / `↓`, `PageUp` / `PageDown` | choose a file: one, or 10 at a time |
| `Enter` | search for the blocks that hold it |
| `d` | delete it: `y` deletes, `n` or `Esc` cancels. This can't be undone |
| `Esc` | close |

A file stays until you delete it here (or in the Mac app). The blocks that point at it are not changed: they show `((file:id))` dim. You can't open a file here; the Mac app shows images and PDFs.

### Rename and merge
1. Open the page. In NAV mode, press `r`.
2. Type the new name, `Enter`. Every link to the page in the graph changes too, whatever its case, and keeps its form: `[[old name]]` stays a `[[ ]]` link, `#old` stays a tag.
   - The pages under it are renamed with it: *a* to *z* makes *a/b* into *z/b*, with their links. The message says how many (`Renamed 4 pages`).
   - Changing only the case (*Rust* to *rust*) is fine.
3. If the name already exists, you are asked to merge: `y` moves this page's blocks to the end of that page; `n` or `Esc` cancels. If pages under it land on existing pages too, you are asked once for all.

Not allowed: renaming a journal or a task state (*LATER*, *TODO*, *DOING*, *DONE*), renaming to a date, an empty name, a name that holds `[[` or `]]` or starts with `[` or ends with `]`, the name the page already has (`That is the current name`), and a name the pages under it could not keep, such as one ending in `/` (`Pages under it can't keep that name`). A single `[` or `]` inside a name is fine. Spaces at the ends of the name are dropped.

### When pages disappear
A page with no text of its own and no references left is removed, with a message: `Removed page "Alice": no content, no references`. The page you are on is only checked when you leave it. A page made by a link you typed in this visit goes without a message when the link goes again; so does an empty journal.

### Mouse
- Click a field to type in it.
- Click a journal, a page or a task state to open it. In the graphs list, click a graph to open it, or *+ New graph* to name a new one.
- Click in the text, on a link too, to put the cursor there in EDIT mode.
- Right-click a link for the box of the block's links (see *Links to pages and blocks*). If your terminal keeps the right click for itself, turn on *Left click asks to open* on the options screen.
- Click a block's `- `, or a dim row above a linked block, to open that block alone. Click the title of a linked reference to open the page it is on.
- Click a row of the hierarchy list, or a part of a title like `a / b / c`, to open that page.
- The wheel scrolls only what is under the pointer. A key brings the page back to the cursor and, if a day is open, the journals to that day; the pages list stays until you open a page.
- Dragging selects nothing: the program takes the mouse and copies nothing on a drag. Select with `Shift` + arrows.

### Options
`o` in NAV mode. `↑` `↓` select a setting, `←` `→`, `Enter` or `Space` change it, `Esc` closes. To change a key: `Enter`, then Ctrl, Alt or Cmd with a letter or `]` (Cmd can have Shift too); for the search key, one plain letter.

A change works at once and is written to the config file at once: a message says `config.toml updated`. Your comments and layout in that file are kept.

## Config file
`~/.config/log-vault/config.toml`, or `$XDG_CONFIG_HOME/log-vault/config.toml` (optional). Everything here can also be set on the options screen, except a colour that is not one of its 16 names.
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
open_link = "ctrl-]"          # a list of the block's links, to open one
open_block = "ctrl-b"         # the block alone
back = "ctrl-o"               # the previous page
search = "f"                  # one letter, pressed in NAV mode. Not r, g, o, u, h or l

[theme]
accent = "cyan"               # a color name, "#rrggbb", "0" to "255" or "reset"
border = "darkgray"
error  = "red"
```
- Text that is not wrapped is cut with `…`. The block you are typing in scrolls sideways instead.
- Every action in `[keys]` needs its own key. With Ctrl, letters that do something else (like `q`, `f`, `k`) can't be used.
- A mistake in the file, or a file that can't be read: all settings are the defaults and a one-line warning is shown, under the import's message if you just imported. The options screen writes to such a file only if the change corrects the mistake: a new value in place of the wrong one. Any other change applies until you quit, and the file has to be fixed first. When a change corrects the mistake, the file's other settings apply from the next start.

### Cmd+Z on a Mac
`Cmd+Z` undoes and `Cmd+Shift+Z` redoes, on top of the keys set in `[keys]`, unless `[keys]` gives that key to another action. Nothing to set up in log-vault.

It only works when your terminal passes Cmd keys on to the app, and many don't:

| Terminal | `Cmd+Z` reaches log-vault |
|---|---|
| Alacritty | No (tried) |
| macOS Terminal | No (tried) |
| iTerm2 | Not tried. It uses `Cmd+Z` for its own menu, so probably not |
| kitty, Ghostty, WezTerm | Not tried. They have the newer key reports that can carry Cmd |

- **In a terminal that sends Cmd keys,** you can also make a Cmd key the set key: on the options screen (`Enter` on *Undo key*, then press it), or `undo = "cmd-z"` in the file.
- **In one that doesn't,** use `Ctrl-Z` / `Ctrl-R`, or make the terminal send Ctrl-Z for `Cmd+Z` (below). Pressing a Cmd key on the options screen does nothing: the key never arrives.
- **To see what your terminal sends:** run `log-vault --keys` and press the key. It prints every key that arrives and opens no database. If nothing is printed for `Cmd+Z`, the terminal keeps that key for itself.

Making the terminal send Ctrl-Z for `Cmd+Z` (written from the terminals' docs, not tried). This works only while undo and redo are `Ctrl-Z` and `Ctrl-R`:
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

**`Cmd+Enter`** (the next task state) also depends on the terminal, and is not tried in any. Many use it for their own windows, such as full screen. `log-vault --keys` shows whether it arrives. If it doesn't, use `Ctrl-T`, or make the terminal send Ctrl-T in the same way: hex code `0x14` in iTerm2, `chars = "\u0014"` for the key `Return` in Alacritty. A terminal that sends it as a plain `Enter` starts a new block.

## If something goes wrong
| You see | Meaning |
|---|---|
| `Wrong password, or not a log-vault database` | The file can't be decrypted with that password. |
| `This database is already open in another log-vault` | Another window of the terminal app, or the Mac app, has it open. Quit that one, then type the password again. |
| `Enter a name` | A page or graph name was left empty. |
| `Names can't hold [[ or ]], or start with [ or end with ]` | A page name that could not be written as a link. `a]b` is fine; `a]` is not. |
| `This database was made by an older log-vault. Create a new one and import again.` | The file was made by another version of log-vault. It is not changed. Move it aside, create a new database, and import your Logseq export again. |
| `Can't open the browser: …` | The system's command could not be started: `open` on a Mac, `xdg-open` on Linux. If it starts and then fails, log-vault doesn't know. |
| `Can't copy the address: …` | The clipboard command failed or is missing: `pbcopy` on a Mac, `wl-copy` or `xclip` on Linux. |
| `An empty block can't be opened` | `Ctrl-B` or a click on `- `, on a block with no text. |
| `Task tracking is off` | You pressed the task key while *Task tracking* is off. Turn it on in the options (`o` in NAV). |
| `A task state can't be renamed` | *LATER*, *TODO*, *DOING* and *DONE* keep their names. |
| `That folder doesn't exist` | Only with `log-vault <path>`: create the folder first. |
| `Couldn't save: …` | A save failed, e.g. because the disk is full. Your text is still on the screen, and the app stays on this page until it is saved. It tries again each time you pause after typing or try to leave; a linked reference you emptied, only when you leave. |
| `Couldn't save: … Ctrl-Q again quits without saving` | Saving failed while quitting. Press `Ctrl-Q` again to quit and lose the unsaved text, or any other key to stay. |
| `Database error: …`, `File error: …` | Reading or writing the database or a file failed. The rest of the line is the system's own reason. |
| `That no longer exists` | The page, block or graph was removed in the meantime. |
| `Import failed: …` | The import file was read, but its pages could not be stored. None are kept. |
| `Can't read <file>: …` | The import file is missing, can't be opened, or is not a text file. On macOS, terminal apps may be blocked from Downloads, Desktop and Documents: move the file, or allow your terminal in System Settings → Privacy & Security → Files and Folders. |
| `Not EDN: line 3, column 7: …` | The import file is damaged or isn't an EDN file. |
| `This is a Logseq DB-graph export…` | The export comes from a database-based Logseq graph. Not supported yet. |
| `Not a Logseq EDN export` | It is EDN, but not Logseq's *Export graph → EDN* file. |
| `the background worker stopped` (app exits) | An internal error. Your last saved text is safe in the database. |
