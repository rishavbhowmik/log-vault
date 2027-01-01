# Manual: the Mac app

A trial of log-vault in a window. The terminal app has its own manual, `docs/manual.md`. Both use the same database, the same keys for writing, and the same rules for text, links and search.

## Start
The app uses the terminal app's file: `~/.local/share/log-vault/log-vault.db` (or `$XDG_DATA_HOME/log-vault/log-vault.db`, if the app is started from a terminal where that is set). The start screen shows it.

- **No file yet:** Create database. Type a password (8+ characters), `Enter`, the same again, `Enter`. There is no way to recover a forgotten password. The first graph is named *Personal*.
- **After that:** Open database. Type the password, `Enter`. The graph you used last opens, on today's journal, with the cursor in an empty block at its end.

**One app at a time:** while one has the database open, the other says `This database is already open in another log-vault`. Quit the first one, then try again.

The graph you used last opens, also if that was in the terminal app.

## The window
Left: the journal, or the open page. Right: search, tasks and what you used last. There is no title bar: drag the window by the empty space in its top row, or double-click there to zoom it.

| Where | What |
|---|---|
| Top row, left | `←` back to the page before (`Ctrl-O`), and `→` forward again to the one you came back from. When something else than the journal is open, a third button goes back to the journal, on the day you were on |
| Top row, middle | *↑ Today's journal*, only while the journal is on an older day |
| Top row, right of the page | the name of the graph. A click opens a menu: the graphs, import and options (see *Graphs*, *Import from Logseq*, *Options*) |
| Top row, right | *Search* |
| *Tasks* | the four task states, each with the number of blocks that name it. A click opens the state: its tasks are in boxes, and you can change them there |
| *Recent pages* | the 10 pages you wrote in or linked to last. *All* opens the list of every page, A→Z, without the journals |
| *Recent files* | the 5 files added last. A click shows an image or a PDF. *All* opens *The list of files* |

At the top right of a page is its state: `Typing…`, `Saved`, or what went wrong.

### Journal
One day fills the window. Scroll past the end of a day to go to the day before; scroll up past its start to come back. One swipe goes one day at most. One that scrolls within the day stops at its end, where the day gives a little and springs back: the next one goes on. A mouse wheel stops at the end for a moment, and goes on if you keep turning.

A mouse wheel glides everywhere in the app, instead of jumping by a step at each notch. It does not if *Reduce motion* is on in the system settings.

There is empty space below the text of a day or a page, so you can scroll the last line up to the middle of the window and go on writing there.

- *↑ Today's journal*, at the top of an older day, goes to today's journal. At midnight, or when the Mac wakes up later, today becomes the new day within a minute. What is on your screen stays as it is, also while you write.
- A day you leave empty is not kept.
- While a page is open the journal stays on its day.
- A day after today opens by a link or by search, as a page.

**The cursor** is where you left it when you open a page or a day again. On a first visit, or if the text was changed from another place since, it is in an empty block at the end of a journal, or in the first block of another page.

## Writing
Each block is a row with a dot. Click in a block to write in it. Click the empty space of a page to write in a new block at its end.

| Key | Action |
|---|---|
| `Enter` | break the block in two at the cursor: the text after it goes to a new block below. At the end, a new empty block below; at the start, a new empty block above. In a nested block that is still empty: one level up, unless another block of its level comes after it |
| `Shift+Enter` (also `Alt+Enter`, `Ctrl-J`) | a new line in the same block |
| `- ` at the start of a later line | that line and those after it become a new block below |
| `Tab` / `Shift+Tab` | the block and its children one level deeper / back |
| `Backspace` at the start of a block | join it to the block above. The blocks under it are kept |
| `Delete` at the end of a block | join the block below to it |
| `Cmd+Z` / `Cmd+Shift+Z` (also `Ctrl-Z` / `Ctrl-R`) | undo / redo |
| `Ctrl-T` or `Cmd+Enter` | the block's next task state: nothing, `TODO`, `DOING`, `DONE`, nothing. A `DONE` block is dim, except while you write in it |
| `Home` / `End` (`Ctrl-A` / `Ctrl-E`) | start / end of the row on screen |
| `PageUp` / `PageDown` (`Fn+↑` / `Fn+↓`) | the cursor a window's height up / down |
| `Ctrl-K` | delete to the end of the line |
| `Cmd+C`, `Cmd+X`, `Cmd+V` (also `Ctrl-C`, `Ctrl-X`, `Ctrl-Y`) | copy, cut, paste (see *Copy and paste*) |
| `Ctrl-]` | choose one of the block's links to open |
| `Ctrl-B` | open the block alone (see *One block alone*) |
| `Ctrl-O` | back to the page before |
| `Cmd+F` | search |
| `Cmd+,` | options |
| `Cmd+Q`, or the red button of the window | save and quit |

**The arrow keys** go through the page as one text:

- `↑` on the first line of a block goes to the block above, `↓` on the last line to the one below. The cursor stays in its column.
- `←` at the start of a block goes to the end of the one above, `→` at its end to the start of the one below.
- From the last block they go on into the linked boxes, and back. They stay on the page: to go to another day, scroll.
- With `Shift` they select, inside one block.

Also to know:

- It saves by itself about 0.8 seconds after you stop typing, when you go to another page or box, and when you quit. If the app is killed, what you typed since your last pause is lost.
- Empty blocks at the end of a page are not kept.
- **Undo** is for a whole page, with its linked boxes. It is kept for the pages on screen and the last 8 others, until you quit. If the text was changed from another place, its undo steps are dropped, and the first undo that finds nothing says so. Typing over selected text is two steps, as in the terminal app.

### Right click
A right click on a block, or on its dot, opens a menu. It also selects the word under it.

| Entry | Action |
|---|---|
| *Open link* | only on a link: open it |
| *Copy address* | only on a web address: copy it to the system clipboard |
| *Edit link text…* | only on a link that is not a web address: give it your own words |
| *Cut*, *Copy*, *Paste* | the selected text |
| *Copy block reference* | copy `((id))`, a link to this block |
| *Open block alone* | as `Ctrl-B` |
| *Next task state* | as `Ctrl-T` |
| *Indent*, *Outdent* | as `Tab` and `Shift+Tab` |
| *Delete block* | the block and the blocks under it. The menu says how many. Undo brings them back |

`Esc`, any other key, or a click beside the menu closes it.

### One block alone
`Ctrl-B`, a click on the dot of a block, or a click on a dim row above one opens that block alone: the block and those under it, with the blocks above it dim on top. An empty block can't be opened so.

- `Ctrl-O` goes back to where you were.
- A click on the title opens the whole page, with the cursor in that block.
- Empty the block and leave: it is deleted from its page.

### Copy and paste
- What you copy or cut stays in the app. It never goes to the system clipboard, which other programs can read.
- `Cmd+C` with nothing selected copies a reference to the block, `((id))`.
- `Cmd+V` pastes what was copied last, in the app or in another program. To know which, the app reads the system clipboard when you copy and when you paste.
- Pasted lines go into the block you are in. From the first one that starts with `- `, the rest becomes blocks.

## Links
`[[Name]]`, `#Name` and `#[[Name with spaces]]` link to a page, and create it if it doesn't exist. `((id))` links to one block. `https://…` is a link too. Links are coloured.

- **To open a link,** `Cmd`+click it, or right-click it and choose *Open link*. A link to a block opens that block alone, a link to a file shows the file, and a web address opens in your browser.
- **With the keyboard:** `Ctrl-]` lists the links of the block. `↑` / `↓` choose, `Enter` opens, `C` copies a web address to the system clipboard, `Esc` closes.
- **A link to a block** shows the first line of that block, underlined, also while you write. It takes one line at most; a longer text is cut with `…`. For the cursor it is one character: the arrow keys step over it, and `Backspace` deletes all of it.
- If that block is deleted or empty, `((id))` is shown, dim.
- **To give a link your own words,** right-click it and choose *Edit link text…*. An empty text takes them away again. Or type them in `[ ]` right before it: `[my teacher]((Alicia Keys))` links to a page, `[how I started]((id))` to a block, `[the plan]((file:id))` to a file. Only the text is shown. For the cursor it is one character.

### Suggestions while typing a link
Type `[[` or `#` for page names, `((` for blocks, `((file:` for files, or `[text]((` for pages and blocks. A list opens at the cursor and narrows as you type.

| Key | Action |
|---|---|
| `↑` / `↓` | choose |
| `Enter` or `Tab`, or a click | write the chosen link |
| `Esc` | close the list; what you typed stays |

- With no name typed yet, `[[` lists your recent pages. `+ New page` is always last and keeps the name you typed.
- For blocks, the list first holds only those that are linked to or were edited in the last 30 days. Once a word has 3 characters, all blocks are searched.
- For files, each row shows a small picture, or an icon for a file without one, and the day the file was added. The list starts with those that many blocks use or that were added in the last 30 days. Type any part of the name to find any file.

### Linked references
Below a page's own blocks is a box for each block on another page that links to it, with the blocks under it. Its title is the page it is on; the blocks above it are shown dim.

- Write in it right there. The change is saved on its own page.
- Click its title to open that page, with the cursor in that block.
- Empty or delete it, and it is deleted from its page when you leave the page you are on. Until then undo brings it back.
- The first 30 are shown. `↓ more` shows the next ones.

## Pages
### Pages under a page
A `/` in a name puts a page under another: `[[Yoga/Asanas]]` is under *Yoga*. What counts as such a name: `docs/manual.md`, *Hierarchy*.

- **The way up** is in the title, `Yoga / Asanas`. Click a part to open that page.
- **The way down** is the list *Hierarchy*, below the page's own blocks. Click a row to open that page.

### Rename and merge
Click the pencil beside the title of a page, type the new name, `Enter`. Journals and the four task states have no pencil.

- Every link to the page changes too, and the pages under it are renamed with it.
- **If the name exists already,** you are asked to merge: this page's blocks then go to the end of that page. *Cancel* goes back to the name. A merge can't be undone.
- Undo starts anew on the renamed page, on the pages whose text changed with it, and on all pages that are not on screen.
- What is refused, and why: `docs/manual.md`, *Rename and merge*.

## Graphs
A graph is a set of pages of its own, in the same database. The name of the open one is at the top right of the page. Click it for the menu:

| Entry | Action |
|---|---|
| a graph | open it, on today's journal. The one with the tick is open now |
| *New graph…* | type a name. The new graph opens |
| *Rename this graph…* | another name for the open graph |
| *Import from Logseq…* | see *Import from Logseq* |
| *Options…* | see *Options* |

- Everything is saved first. If that fails, the graph you are in stays open.
- Undo, the way back, and what you copied in the app end with the switch.
- A screenshot goes into the graph that is open.

## Import from Logseq
1. In Logseq: `…` menu → *Export graph* → **EDN**. You get one `.edn` file. For images and other files, put it in the folder of your Logseq graph, beside the folder `assets`.
2. In the menu with the graphs: *Import from Logseq…*. Choose the file.
3. The name of the new graph is the file's name; change it if you like. *Import*.

The new graph opens, and a message says what came in. Your other graphs are not touched. If something is wrong with the file, the box says so, and nothing is stored. macOS may ask whether log-vault may read the folder: without that, files in `assets` count as not found.

What is converted, and what to delete afterwards: `docs/manual.md`, *Import from Logseq*.

## Options
*Options…* in the menu with the graphs, or `Cmd+,`. A change works at once.

| Option | |
|---|---|
| *Task tracking* | off: no tasks on the right, and `Ctrl-T` does nothing. The words and pages stay |
| *Click asks to open* | on: a click on a link lists the links of the block, as `Ctrl-]` does |
| *Colour* | the colour of the app |

They are kept in `~/.config/log-vault/gui.toml` (or `$XDG_CONFIG_HOME/log-vault/gui.toml`), written as in the terminal app's `config.toml`. That file is not read here: its keys and colours are those of a terminal. The keys of the Mac app can't be changed.

## Files
Drag files from the Finder onto the window. Any kind of file works; a folder doesn't. Where it lands is marked while you drag.

| Dropped | The file goes |
|---|---|
| on a block | to the end of its text |
| beside the blocks | into a new block at the end of the page |
| several at once | the first as above, each other one into a new block below it |

- **A file that is stored already** is noticed by its contents, whatever its name. The app then asks: *Use the stored one* (`Enter`), which takes no more space, *Store it again*, or *Cancel* (`Esc`, or a click outside).
- A block shows the name of the file, and below its text a small picture if it is an image or a PDF (see *Images and PDFs*). Its text is `((file:id))`. For the cursor it is one character, as a link to a block is.
- The file is stored in the encrypted database. The original stays where it was, not encrypted: delete it yourself if you don't want it there.
- You can go on writing while a file is stored. `Cmd+Q` waits for it.
- To put a stored file into another block, type `((file:` there and choose it.
- Undo takes the file out of the block, but it stays in the database.
- Search finds a block by the name of its file, and shows the small pictures of the images and PDFs in it, 8 at most.

### Screenshots
While the app is open and unlocked, two shortcuts work in every program:

| Key | Action |
|---|---|
| `Ctrl+Shift+4` | every screen stands still and gets darker. Drag an area: that part is the picture. `Esc`, or a click without dragging, takes nothing |
| `Ctrl+Shift+3` | the whole screen the pointer is on. It flashes |

- **The picture goes into today's journal,** as a new block at its end, whatever page is open. The day is the one on which you pressed the keys. The block shows the time it was taken, `Screenshot 2026-12-29 14:03:22`: that is the link's own text, and you can change it (*Edit link text…*). The file is named `Screenshot 2026-12-29 at 14.03.22.png`.
- You stay in the program you were in. The window of log-vault doesn't come to the front.
- **Never on disk, never on the clipboard:** the picture is taken in memory and stored in the encrypted database. The system's own `Cmd+Shift+3` and `Cmd+Shift+4` still save to the Desktop, not encrypted.
- **Permission:** the first time, macOS asks to allow *Screen Recording* for log-vault (System Settings, Privacy & Security). Allow it, then start log-vault again. From time to time macOS asks again.
- If another program uses the same keys, both get them.
- It needs macOS 14 or later. The pointer is not in the picture.
- Undo takes the picture out of the journal, but it stays in the database, as any file does.

### Images and PDFs
A click on the small picture shows the file over the whole window. So does `Cmd`+click on its name, *Open link* in the menu, or a click in the list of files.

| Key | Action |
|---|---|
| `Cmd` `+` / `Cmd` `−` / `Cmd+0` | larger / smaller / as at first. On an image also by pinching |
| `↑` / `↓`, `PageUp` / `PageDown`, `Home` / `End` | move through a PDF |
| `Esc` | close |

- **Images:** PNG, JPEG, GIF, WebP, BMP, HEIC and TIFF. The end of the file's name says what it is.
- **Other files** (tables, slides, text) are stored and listed, but can't be shown.
- The file is read into memory to show it. It is never written to the disk outside the database.
- Text in a PDF can't be selected or copied.
- The small pictures are made in the background, the first time a file is on screen (in a block, in search, in a list), and kept in the database. A file over 200 MB gets none. One over 1 GB can't be shown.

### The list of files
**The list,** *All* beside *Recent files*, shows every file with its size, the day it was added, and how many blocks point at it. The last added is first. A file stays until you delete it here with the bin. That can't be undone. Blocks that point at it then show `((file:id))`, dim.

## Search
`Cmd+F`, or *Search* on the right. It searches the page names, the names of the files and the text of every block, and updates as you type. Only what was found has a heading.

| Key | Action |
|---|---|
| `↑` / `↓` | choose a result |
| `Enter`, or a click | open it. A text result opens its page, with the cursor in that block. An image or a PDF is shown over the results; `Esc` goes back to them |
| the same on `↓ more pages` / `↓ more files` / `↓ more text` | show 3 more pages / 3 more files / 5 more text results |
| `Esc`, or a click outside | close |

- **Pages and text** are found, and ordered, as in the terminal app: `docs/manual.md`, *Search*.
- **Files** are found by any part of the name, from the first letter on, also when no block points at them. The order is that of the list after `((file:`.

## If something goes wrong
| You see | Meaning |
|---|---|
| `Wrong password, or not a log-vault database` | The file can't be decrypted with that password. |
| `This database was made by an older log-vault. …` | This version can't read the file, and doesn't change it. Move the file away, then start the app again to create a new one. |
| `This database is already open in another log-vault` | The terminal app, or another copy of this app, has it open. Quit that one. |
| `The password needs 8 or more characters` | Choose a longer one. |
| `Passwords don't match` | The second one differs from the first. Type it again. |
| `Couldn't save: …` | Your text is still in the app. It tries again when you type or leave the page. |
| `Can't show this file: …`, `This PDF can't be read`, `This PDF has a password of its own` | The file is stored, but can't be shown. |
| `To take screenshots, allow log-vault in System Settings, …` | macOS doesn't let the app see the screen yet. See *Screenshots*. |
| `macOS didn't give log-vault the keys ⌃⇧3 and ⌃⇧4` | One of the screenshot shortcuts, or both, won't work. Start log-vault again. |
| `Couldn't take a screenshot…` | Nothing was stored. The rest of the line is the reason. |
| `Couldn't add …` | The file is not stored. The rest of the line is the reason. |
| `The block is gone. … is in Files.` | The file is stored, but the block it was dropped on was deleted meanwhile. |
| `gui.toml ignored: …` | The settings file has a mistake, so the app uses its own settings. Fix the file, then start the app again. |
| `gui.toml has a mistake…`, `Can't write gui.toml: …` | The change works until you quit, but is not in the file. |
| `Task tracking is off` | You pressed the task key. Turn it on in the options. |
| `Couldn't save, so nothing was renamed`, `Couldn't save, so nothing opened` | Some text could not be saved. The page it is on says why. |
| `Quit without saving?` | Something could not be saved while quitting, e.g. because the disk is full. The rest was saved. The message says why, and on which pages. *Stay* (`Enter` or `Esc`) keeps the app open with your text: make room, then quit again. *Quit without saving* loses what you wrote there since the last save. |
| `Database error: …` | The page could not be read. The rest of the line is the reason. |
