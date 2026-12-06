# Manual

## Start
`log-vault` uses one file: `~/.local/share/log-vault/log-vault.db` (or `$XDG_DATA_HOME/log-vault/log-vault.db`). The screen always shows it.

**First time** (no file yet): Create database.
1. Type a password (8+ characters), the same again, and a name for your first graph.
2. `Enter`. The file is created and the editor opens on today's journal.

There is no way to recover a forgotten password.

**After that**: Open database.
1. Type the password, `Enter`. The spinner shows "Unlocking database…".
2. The editor opens on today's journal, in the graph you used last.

Wrong password: the error shows, the password is cleared. Type it again.

| Key | Action |
|---|---|
| `Tab` / `Shift-Tab` | next / previous field |
| `Enter` | open / create |
| `Ctrl-Q` | quit |

A different file: `log-vault <path>`. Its folder must exist.

## Import from Logseq
1. In Logseq: `…` menu → *Export graph* → **EDN**. You get one `.edn` file.
2. Run `log-vault --import <file.edn>`. The screen shows what will be imported, e.g. `Import  ~/notes.edn → new graph "notes"`.
3. Type your password, `Enter`. The spinner shows "Importing…", then the new graph opens and the status bar says e.g. `Imported 312 pages, 4,210 blocks into "notes"`.

- The import always goes into a **new graph** named after the file (`notes (2)` if taken). Your other graphs are not touched.
- Logseq journals (`Dec 6th, 2026`) become log-vault journals (`2026-12-06`), and references to them follow.
- If the import fails, nothing is written. The message says why.
- The `.edn` file is not encrypted. Delete it when you are done.
- A database at another place: `log-vault --import <file.edn> <path>`.

Only exports from Logseq file graphs work for now. What exactly is converted: `docs/concepts.md`, *Import*.

## Editor
Left: journals, one row per day, newest first (days with nothing written are dim). Middle: the open page. Right: all other pages, A→Z. Bottom: mode, keys, what is running in the background, and the graph you are in.

`Esc` switches between writing (EDIT) and moving around (NAV). That is the only mode key. In NAV the arrow keys take you anywhere.

### Writing (EDIT mode)
```
- a block
  - a child block (2 spaces deeper)
    a second line of the same block
- [[Alice]] links this block to the page Alice
```
- Start each block with `- `. `Tab` inserts 2 spaces.
- It saves by itself shortly after you stop typing, when you change page, and when you quit.
- Typing `[[Name]]` creates the page *Name*.

| Key | Action |
|---|---|
| `Ctrl-]` | open the reference under the cursor |
| `Ctrl-O` | back to the previous page |
| `Esc` | NAV mode |
| `Ctrl-F` | full screen on / off |
| `Ctrl-U` / `Ctrl-R` | undo / redo |
| `Shift` + arrows | select; `Ctrl-C` copy, `Ctrl-X` cut, `Ctrl-Y` paste |
| `Ctrl-Q` | save and quit |

### Linked references
A page is a stack of small editors, each in its own box: first the page's own text, then one box for every block elsewhere that references it, titled with its source page.
- `↓` on the last line of a box moves into the next box. `↑` on the first line moves back.
- Edit one, and the source page (e.g. the journal) changes.
- Empty one and move off it: the block is deleted from its source page.

### Moving around (NAV mode)
The screen has three columns: journals, the page, pages. `Esc` starts you in the page.

| Key | Action |
|---|---|
| `←` / `→` | the column to the left / right |
| `↑` / `↓` in journals | the day after / before. It opens as you move, written or not |
| `↑` / `↓` in pages | the page above / below. It opens as you move |
| `↑` / `↓` in the page | the box above / below (own text, then each linked reference) |
| `PageUp` / `PageDown` | a screenful at a time, in journals and pages |
| `Enter` or `Esc` | write, in the selected page and box |
| `r` | rename the open page (not journals) |
| `g` | graphs list |
| `Ctrl-F` | full screen on / off |

**Writing on a past day:** `Esc`, `←`, `↓` until you reach the day, `Enter`, write. A day you leave empty is not kept.

The lists only load the rows you can see, however many journals and pages there are. Every one can still be reached with the arrows.

### Graphs list
| Key | Action |
|---|---|
| `↑` / `↓` | select |
| `Enter` | open the graph on today's journal |
| `Enter` on *+ New graph* | type a name, `Enter` to create it, `Esc` to cancel |
| `Esc` | back to journals |

### Rename and merge
1. Open the page, `Esc`, then `r`.
2. Type the new name, `Enter`. Every `[[old name]]` in the graph changes too.
3. If the name already exists, you are asked to merge: `y` moves this page's blocks to the end of that page; `n` cancels.

Not allowed: renaming a journal, renaming to a date, names that are empty or contain `[` or `]`.

### When pages disappear
A page with no text of its own and no references left is removed. The status bar says so: `Removed page "Alice": no content, no references`. The page you are on is only checked when you leave it.

### Mouse
- Click a field, a journal, a page, or a graph to select it.
- Click in the text to put the cursor there. Click a `[[reference]]` to open it.
- The wheel scrolls what is under the pointer.

## Config file
`~/.config/log-vault/config.toml` (optional).
```toml
[layout]
editor_width_percent = 66     # 20 to 90

[theme]
accent = "cyan"               # color names or "#rrggbb"
border = "darkgray"
error  = "red"
```
A mistake in the file: defaults are used and a one-line warning is shown.

## If something goes wrong
| You see | Meaning |
|---|---|
| `Wrong password, or not a log-vault database` | The file can't be decrypted with that password. |
| `That folder doesn't exist` | Only with `log-vault <path>`: create the folder first. |
| `Couldn't save: … Ctrl-Q again quits without saving` | Saving failed while quitting. Press `Ctrl-Q` again to leave anyway (the unsaved text is lost), or any other key to stay. |
| `Can't read <file>: …` | The import file is missing or can't be opened. On macOS, terminal apps may be blocked from Downloads, Desktop and Documents: move the file, or allow your terminal in System Settings → Privacy & Security → Files and Folders. |
| `Not EDN: line 3, column 7: …` | The import file is damaged or isn't an EDN file. |
| `This is a Logseq DB-graph export…` | The export comes from a database-based Logseq graph. Not supported yet. |
| `Not a Logseq EDN export` | It is EDN, but not Logseq's *Export graph → EDN* file. |
| `the background worker stopped` (app exits) | An internal error. Your last saved text is safe in the database. |
