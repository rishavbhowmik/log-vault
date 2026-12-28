# Manual: the Mac app

A trial of log-vault in a window. The terminal app has its own manual, `docs/manual.md`, and can do more. Both use the same kind of database file and the same rules for text, links and search.

## Start
The app uses one file: `~/.local/share/log-vault/gui-trial.db` (or `$XDG_DATA_HOME/log-vault/gui-trial.db`). The start screen shows it. It is not the terminal app's own file.

- **No file yet:** Create database. Type a password (8+ characters), `Enter`. You type it only once, so type it with care: there is no way to recover it. The first graph is named *Personal*.
- **After that:** Open database. Type the password, `Enter`. The graph you used last opens, on today's journal, with the cursor in an empty block at its end.

**For what the app can't do yet,** open the same file in the terminal app: `log-vault ~/.local/share/log-vault/gui-trial.db`. Quit the Mac app first: nothing stops the two from overwriting each other's text.

## The window
Left: the journal, or the open page. Right: *Search*, *Today*, *Back to journal* (when a page is open), and the 20 pages you wrote in or linked to last.

At the top right of a page is its state: `Typing…`, `Saved`, or what went wrong.

### Journal
One day fills the window. Scroll past the end of a day to go to the day before; scroll up past its start to come back. One swipe, or one turn of the wheel, goes one day at most.

- *Today* goes to today's journal. Today is the day the app was started.
- A day you leave empty is not kept.
- While a page is open the journal stays on its day.
- A day after today opens by a link or by search, as a page.

## Writing
Each block is a row with a dot. Click in a block to write in it. Click the empty space of a page to write in a new block at its end.

| Key | Action |
|---|---|
| `Enter` | a new block below |
| `Shift+Enter` | a new line in the same block |
| `Tab` / `Shift+Tab` | the block and its children one level deeper / back |
| `Backspace` at the start of a block | join it to the block above. Not if the block has children |
| `Cmd+Z` / `Cmd+Shift+Z` (also `Ctrl-Z` / `Ctrl-R`) | undo / redo |
| `Cmd+C`, `Cmd+X`, `Cmd+V` | copy, cut, paste (see *Copy and paste*) |
| `Cmd+F` | search |
| `Cmd+Q` | save and quit |

The arrow keys move inside one block. To go to another block, click it.

- It saves by itself about 0.8 seconds after you stop typing, when you go to another page or box, and when you quit. If the app is killed, what you typed since your last pause is lost.
- Empty blocks at the end of a page are not kept.
- **Undo** is for a whole page. Each linked box has its own undo. It is kept for the pages on screen and the last 8 others, until you quit. If the text was changed from another place, its undo steps are dropped.

### Right click
A right click on a block, or on its dot, opens a menu. It also selects the word under it.

| Entry | Action |
|---|---|
| *Open link* | only on a link: open it |
| *Cut*, *Copy*, *Paste* | the selected text |
| *Copy block reference* | copy `((id))`, a link to this block |
| *Indent*, *Outdent* | as `Tab` and `Shift+Tab` |
| *Delete block* | the block and the blocks under it. The menu says how many. Undo brings them back |

`Esc`, any other key, or a click beside the menu closes it.

### Copy and paste
- What you copy or cut stays in the app. It never goes to the system clipboard, which other programs can read.
- `Cmd+C` with nothing selected copies a reference to the block, `((id))`.
- `Cmd+V` pastes what was copied last, in the app or in another program. To know which, the app reads the system clipboard when you copy and when you paste.
- Pasted text goes into the block you are in, also when it has several lines.

## Links
`[[Name]]`, `#Name` and `#[[Name with spaces]]` link to a page, and create it if it doesn't exist. `((id))` links to one block. Links are coloured.

- **To open a link,** `Cmd`+click it, or right-click it and choose *Open link*. A link to a block opens its page, with the cursor in that block.
- **A link to a block** shows the first line of that block, underlined, also while you write. It takes one line at most; a longer text is cut with `…`. For the cursor it is one character: the arrow keys step over it, and `Backspace` deletes all of it.
- If that block is deleted or empty, `((id))` is shown, dim.

### Suggestions while typing a link
Type `[[` or `#` for page names, or `((` for blocks. A list opens at the cursor and narrows as you type.

| Key | Action |
|---|---|
| `↑` / `↓` | choose |
| `Enter` or `Tab`, or a click | write the chosen link |
| `Esc` | close the list; what you typed stays |

- With no name typed yet, `[[` lists your recent pages. `+ New page` is always last and keeps the name you typed.
- For blocks, the list first holds only those that are linked to or were edited in the last 30 days. Once a word has 3 characters, all blocks are searched.

### Linked references
Below a page's own blocks is a box for each block on another page that links to it, with the blocks under it. Its title is the page it is on; the blocks above it are shown dim.

- Write in it right there. The change is saved on its own page.
- Click its title to open that page, with the cursor in that block.
- Empty or delete it, and it is deleted from its page when you leave the page you are on. Until then undo brings it back.
- The first 30 are shown. `↓ more` shows the next ones.

## Search
`Cmd+F`, or *Search* on the right. It searches the page names and the text of every block, and updates as you type.

| Key | Action |
|---|---|
| `↑` / `↓` | choose a result |
| `Enter`, or a click | open it. A text result opens its page, with the cursor in that block |
| the same on `↓ more pages` / `↓ more text` | show 3 more pages / 5 more text results |
| `Esc`, or a click outside | close |

What is found, and in which order, is the same as in the terminal app: `docs/manual.md`, *Search*.

## If something goes wrong
| You see | Meaning |
|---|---|
| `Wrong password, or not a log-vault database` | The file can't be decrypted with that password. |
| `The password needs 8 or more characters` | Choose a longer one. |
| `Couldn't save: …` | Your text is still in the app. It tries again when you type or leave the page. |
| The app doesn't quit | Something could not be saved, so it stays open. A failed save in a linked box shows no message yet. |
| `Database error: …` | The page could not be read. The rest of the line is the reason. |
