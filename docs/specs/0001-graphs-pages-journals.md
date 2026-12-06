# 0001 — Database, graphs, pages and journals

## Goal
A Logseq-like journal in the terminal, built with ratatui (+ third-party widgets as needed, e.g. `tui-textarea`).
Every screen is clean and easy to use. **Build only what this spec says.**
Correctness comes first: the data must never drift or leave zombie rows (see *Data rules*).

## Words
| Word | Meaning |
|---|---|
| **Database** | One encrypted SQLCipher file. One password. Holds many graphs. |
| **Graph** | A named set of pages, like a Logseq graph. Names unique per database. |
| **Page** | A named document made of blocks. Names are **case-sensitive**: `[[Rust]]` ≠ `[[rust]]`. |
| **Journal** | A page named by a date (`2026-12-06`). Can't be renamed. |
| **Block** | A `- ` bullet, with any nested child blocks. |
| **Reference** | `[[Page name]]` inside a block. It links the block to that page. |

---

## Flow
```
 log-vault ──▶ file exists? ──yes──▶ Open database ───▶ Editor: last graph used
                    │
                    no
                    ▼
              Create database ───▶ Editor: first graph
```
- **One default file**, never typed in the TUI: `$XDG_DATA_HOME/log-vault/log-vault.db`, or `~/.local/share/log-vault/log-vault.db`. Its folder is created on start (owner-only). Not in Downloads, Desktop or Documents, which macOS blocks for terminal apps.
- The database screens always **show the file**, so you know where your journal is.
- Which screen you get depends only on whether the file exists. There is no switching between them.
- `log-vault <path>` uses another file. Its folder must exist.
- No graph picker on start: the editor opens the **last graph used**. That is stored inside the encrypted database.
- Switch graphs from the editor (`g` in NAV, see *Modes*).

## Screen: Open database
```
┌ log-vault ───────────────────────────────────┐
│                                              │
│   Open database                              │
│                                              │
│   Database  ~/.local/share/log-vault/log-v…  │
│                                              │
│   Password  [ ••••••••                     ] │
│                                              │
│   ✗ Wrong password                           │
│                                              │
│ Enter open · ^Q quit                         │
└──────────────────────────────────────────────┘
```
- `Enter` unlocks → editor on the last graph used, today's journal.
- Wrong password or not a log-vault database → error `Wrong password, or not a log-vault database` (an encrypted file can't tell the two apart), password cleared.

## Screen: Create database
```
┌ log-vault ───────────────────────────────────┐
│                                              │
│   Create database                            │
│                                              │
│   Database  ~/.local/share/log-vault/log-v…  │
│   New file. Your password can't be recovered.│
│   Password  [ ••••••••                     ] │
│   Confirm   [ ••••••••                     ] │
│   Graph     [ Personal                     ] │
│                                              │
│   ✗ Password must be at least 8 characters   │
│                                              │
│ Enter create · Tab next · ^Q quit            │
└──────────────────────────────────────────────┘
```
Creates the database with its first graph → editor on today's journal.
Errors (nothing is created):
- any field empty
- password shorter than 8 characters
- passwords don't match
- the folder doesn't exist (only possible with `log-vault <path>`)

Both database screens: `Tab` / `Shift-Tab` (or `↓` / `↑`) move between fields. Passwords masked.

Form fields (here, and the rename and new-graph fields) are a small single-line input of our own, not `tui-textarea`: a text editor keeps undo copies of what was typed, and a password must be wipeable from memory. After any failed attempt the password fields are cleared.

---

## Screen: Editor
```
┌ Journals ────┐┌ 2026-12-06 ─────────────────────────┐┌ Pages ───────┐
│▶ 2026-12-06  ││ - Morning                           ││  Alice       │
│  2026-12-05  ││   - coffee with [[Alice]]           ││  Rust book   │
│  2026-12-01  ││   - read [[Rust book]]█             ││              │
│              ││ - call mom                          ││              │
│              │└─────────────────────────────────────┘│              │
│              │ Linked references                     │              │
│              │ (none)                                │              │
└──────────────┘                                       └──────────────┘
 EDIT · Esc navigate · ^F full screen           ⠋ Saving…
```
- **Left list: Journals.** One row per day, newest first, going back without end. The top row is today (or a later journal, if one is stored). Days with nothing stored are dim.
- **Right list: Pages.** All non-journal pages, A→Z.
- **The lists load only the rows in view.** The UI tells the worker which days and how many rows are on screen; the worker answers with the stored journals among those days and that window of page names (plus the total). Never the whole graph. Every journal and page is still reachable with the arrow keys.
- **Page area (middle, 2/3):** the open page, as a stack of separate editors, each in its own box:
  - first the page's own blocks, in a box titled with the page name;
  - then *Linked references*: one box per linked block, titled with its source page.
  - Each box is a multi-line `tui-textarea` (typing, undo, selection). The drawing is ours, so all boxes scroll together as one document. The box being edited has the accent color.
- **Status bar:** mode, key hints, then background work or a short alert. When there is neither, the graph name.

Every page has the same layout, journals included:
```
┌ Journals ────┐┌ Alice ──────────────────────────────┐┌ Pages ───────┐
│  2026-12-06  ││ - met at RustConf                   ││▶ Alice       │
│  2026-12-05  │└─────────────────────────────────────┘│  Rust book   │
│  2026-12-01  │ Linked references                     │              │
│              │┌ 2026-12-06 ─────────────────────────┐│              │
│              ││ - coffee with [[Alice]]█            ││              │
│              │└─────────────────────────────────────┘│              │
│              │┌ 2026-12-01 ─────────────────────────┐│              │
│              ││ - lunch with [[Alice]] and Bob      ││              │
│              │└─────────────────────────────────────┘│              │
└──────────────┘                                       └──────────────┘
 EDIT · Esc navigate · ^F full screen                        Personal
```

### Linked references
- Shows every block in the graph that references this page, with its child blocks. Grouped by source page, newest journal first, then pages A→Z.
- If a block and one of its descendants both reference the page, only the top one is listed (the descendant is shown inside it).
- Blocks of the page itself are not listed.
- **Each listed block is editable in place.** The edit is saved into the source block (e.g. in the journal), not into this page. Only that block and its children are written.
- Each one is its own editor, in its own box. `↓` on the last line of a box moves into the next box. `↑` on the first line moves back.
- A linked reference stays listed while you are on the page, even if you edit the `[[reference]]` out of it.
- Emptying a linked reference deletes its block from the source page, but only once the cursor leaves it (so you can clear a block and retype it).

### Block text format
```
- parent block
  - child block (2 spaces per level)
    second line of the same block
- next block
```
- A block starts with `- ` after its indentation. One level = 2 spaces.
- A line without `- ` continues the block above it.
- Text before the first `- ` becomes a block of its own.
- Indentation that skips levels is treated as one level deeper than the parent.
- Text is normalised to this format when a page is loaded, never while typing.

### References
- `[[name]]` makes a reference. The name is trimmed. It can't contain `[`, `]` or a line break.
- References inside `` `inline code` `` and fenced code blocks are ignored. They are also left alone on rename.
- `[[2026-12-06]]` references that day's journal.
- `Ctrl-]` with the cursor on a reference, or a mouse click on it → opens that page.
- `Ctrl-O` → back to the previous page (history).

### Modes
`Esc` is the only mode key: it switches between EDIT and NAV.

**EDIT** (default): typing goes to the box that has the cursor.

**NAV** (`Esc` from EDIT): the arrow keys take you anywhere.
```
 NAV · ←→ column · ↑↓ move in it · Enter or Esc edit · r rename · g graphs
```
- Entering NAV saves first, so the lists are up to date.
- The screen is three columns: Journals, the page area, Pages. One has the focus (accent color). NAV starts in the page area. `←` / `→` move the focus to the next column.
- `↑` / `↓` move inside the focused column:
  - **Journals:** to the day after / before the open journal, whether or not anything is stored for it. That is how a journal is made on a past date: go to the day, `Enter`, write. A day left empty is not stored (data rule 1). If the open page is not a journal, the first press opens the top day in view.
  - **Pages:** to the page above / below the open one, A→Z. It stops at both ends. If the open page is not in the list, `↓` opens the next one in A→Z order.
  - **Page area:** to the box above / below (the page's own blocks, then each linked reference). The selected box has the accent color.
- In the lists the page opens as you move (the previous one is left). `PageUp` / `PageDown` move a screenful.
- `Enter` or `Esc` → back to EDIT, in the selected page and box.
- `r` → rename the open page (not journals).
- `g` → the left list shows the graphs (it takes the room of both lists):
```
┌ Graphs ────────┐
│▶ Personal      │
│  Work          │
│  + New graph   │
```
  - `↑` / `↓` select, `Enter` opens that graph on today's journal. That graph becomes the "last graph used".
  - On *+ New graph* → an inline name field. `Enter` creates and opens it, `Esc` cancels. Errors: empty, or name already used.
  - `Esc` → back to NAV.

**Full screen:** `Ctrl-F` toggles full screen for what has the focus (page area in EDIT, the focused column in NAV).

### Rename (and merge)
```
┌ Rename page ─────────────────────┐
│ [ Rust book                    ] │
│ Enter rename · Esc cancel        │
└──────────────────────────────────┘
```
- Every `[[old]]` in the graph becomes `[[new]]`. Exact, case-sensitive matches only. Code is untouched.
- **New name already exists → merge**, after confirmation:
```
┌ Merge pages ─────────────────────────────┐
│ "Rust" already exists.                   │
│ Merge "Rust book" into it?               │
│ y merge · n cancel                       │
└──────────────────────────────────────────┘
```
  The old page's blocks are appended after the existing page's blocks. All references point to the existing page. The old page is removed.
- Not allowed: renaming journals, renaming a page to a date name (`YYYY-MM-DD`), invalid names (see *References*).
- The spinner shows "Renaming…" while it runs.

### Saving
- Automatic, in the background: shortly after typing stops, when the page changes, and on quit. Typing is never blocked.
- Saving a page only re-reads **that page's** blocks, and only writes the blocks that changed. References are kept in an index, so nothing re-scans the whole graph.
- Saves of one page run one after another, never overlapping. Each save compares against the result of the previous one.

## Storage model
**Blocks are the unit of storage, not page text.** One row per block:

| Field | Meaning |
|---|---|
| `id` | Stable identity. Never reused. |
| `page_id` | Owning page. |
| `parent_id` | Parent block in the same page, or none for top level. |
| `position` | Order among siblings. Unique per parent. |
| `content` | The block's text, can be multi-line. **No** `- ` prefix, **no** indentation: those are generated when rendering. |

Also stored: pages (`graph_id`, `name`, journal or not; name unique per graph), graphs, and the reference index (`block_id → page_id`).

Why: linked references, rename and merge work on single blocks. With rows, each is a small targeted write instead of re-writing whole pages.

Room for later, **not built now**: stable `id`s allow `((block refs))`, FTS5 can index `content`, block properties can be their own table.

### Block identity: what is and isn't guaranteed
- **Linked references: exact.** Each one is its own editor bound to a block `id`, so there's no guessing.
- **Page editor: best effort.** The page's own blocks are one `tui-textarea`, so it only knows text, not block ids. On save, the new text is parsed into blocks and diffed against the last saved blocks:
  - unchanged blocks keep their `id`
  - an edited block keeps its `id` when the diff pairs it one-to-one with an old block
  - otherwise it's a new block with a new `id`. Cut-and-paste moves get new `id`s.
- **Always guaranteed, guess or not:** no text is lost, and the data rules hold.
- ⚠ **Unresolved:** exact identity across page edits needs a block-aware editor (the planned own editor). Until then, nothing in this spec may depend on it. This must be solved before `((block refs))`.

---

## Data rules (must always hold)
1. **A page exists only if it has content or is referenced.**
   - Content = at least one non-empty own block.
   - When a save leaves a page with neither, the page is removed in the same transaction.
   - A page never disappears while it has its own blocks.
2. **Removed pages are announced** in the status bar: `Removed page "Alice": no content, no references`.
   - Silent if the page was created during the current visit to the page being edited (e.g. typing `[[Ali` → `[[Alice]]` briefly creates and removes `Ali`).
   - Journals are removed silently.
3. **The open page is never removed while it is open.** Rule 1 is checked for it when you leave it.
4. **Pages are created by references.** A page appears the moment a saved block contains `[[name]]`. The only other way is writing into the page that is open (that is how a journal starts, today's or a past day's).
5. **The index always equals the text.** The reference index must be exactly what re-parsing every block would give.
6. **No orphans.** Every block belongs to an existing page. A block's parent is in the same page. Every reference points to an existing block and page. Every page belongs to an existing graph. Nothing crosses graphs.
7. **Every write is one transaction.** Block changes and their index updates go together. A crash leaves the old state or the new state, never half.
8. **Trees are sound.** No cycles in parent links. Sibling positions are unique, so the order is always the same.

### How this is proven
- `lv-store` has `check_integrity(graph)`. It verifies rules 1, 5, 6 and 8 from scratch (full re-parse vs stored index).
- Tests call it after every operation. Debug builds also call it after every write.
- **Property tests** (`proptest`) run random sequences of edits, renames, merges and reference add/remove. After each step, `check_integrity` must pass.
- Unit tests for the pure parts in `lv-core`: block parsing, reference extraction (including code spans), rename rewriting, block diff.

### Regression scenarios
| Do this | Must be true after |
|---|---|
| Edit one block in a 100-block page | 1 row updated. All other `id`s unchanged. |
| Insert a block in the middle | Existing `id`s unchanged. 1 new row. (Later siblings get a new `position`; nothing else about them is written.) |
| Indent a block under its sibling | Same `id`, new `parent_id`. |
| Edit a linked reference on *Alice* | Only that journal block (and its children) written. The journal's other `id`s unchanged. |
| Delete a parent block | Its children are gone too. Their references are gone. Unreferenced empty pages removed. |
| Two identical `- todo` blocks, delete the first | Integrity passes. One `todo` remains. Which `id` survives is not specified. |
| Rename *Alice* | Only blocks listed in the index for *Alice* are written. |
| Merge *A* into *B* | *A*'s blocks keep their `id`s, now owned by *B*, placed after *B*'s blocks. |
| Keep typing while a save is running | The next save diffs against the finished save. No lost text, no duplicated blocks. |


---

## Background work and the spinner
- Creating, unlocking, saving, renaming and merging run in the background. The UI never freezes.
- A spinner with a description shows what's running: "Unlocking database…", "Saving…", "Renaming…".
- On database screens, input is ignored while working, except `Ctrl-Q`.

## Mouse
Mouse capture is on (crossterm):
- Click a field to focus it.
- Click a journal, a page or a graph in a list to open it.
- Click in the page area to move the cursor. Click a `[[reference]]` to open it.
- The scroll wheel scrolls whatever is under the pointer.

Draw the cursor through ratatui (`Frame::set_cursor_position`). Never write raw `crossterm::cursor` commands to stdout: they fight ratatui's renderer.

## Keys
| Key | Where | Action |
|---|---|---|
| `Ctrl-Q` | anywhere | quit (finishes a pending save first). If that save fails, the error shows and `Ctrl-Q` again quits without saving. |
| `Tab` / `Shift-Tab` | database screens | next / previous field |
| `Esc` | EDIT / NAV | switch between EDIT and NAV |
| `←` / `→` | NAV | the column to the left / right |
| `↑` / `↓` | NAV | journals: day after / before. Pages: page above / below. Page area: box above / below |
| `PageUp` / `PageDown` | NAV, lists | a screenful at a time |
| `Enter` | NAV | back to EDIT |
| `g` | NAV | graphs list |
| `r` | NAV, on a page | rename |
| `Ctrl-F` | editor | toggle full screen |
| `Ctrl-]` | EDIT | open reference under cursor |
| `Ctrl-O` | EDIT | back to previous page |

## Config file
`~/.config/log-vault/config.toml` (or `$XDG_CONFIG_HOME/log-vault/config.toml`). Optional; built-in defaults if missing.
```toml
[layout]
editor_width_percent = 66

[theme]
accent = "cyan"
border = "darkgray"
error  = "red"
```
Only these keys for now. `editor_width_percent` is 20–90: the page area's share of the width. The two lists split the rest (each at least 14 columns when the terminal has room, enough for a date). Colors are names (`cyan`, `darkgray`, …) or `#rrggbb`. Unknown keys or bad values → defaults plus a one-line warning.

---

## Code shape (testable)
- **`lv-core` (pure):** block parsing and printing, reference extraction, rename rewriting, block diff.
- **`lv-store`:** SQLCipher schema, transactions, the reference index, `check_integrity`.
- **App:** each screen is plain state, changed only by `update(state, event) → effects`. No terminal and no I/O inside.
- **Effects** (unlock, save page, rename…) run on one background worker thread, in order. Each effect gets exactly one reply, which comes back as an event. Plain threads and channels; no async runtime.
- The lists are windows: the worker keeps which rows are in view and sends just those with every page load and save.
- Linked references are saved through a key the worker hands out with the page. The worker keeps which source blocks each key means, so saves can be queued without waiting for replies.
- **Flow tests** without a terminal, e.g.:
  - wrong password → error, password cleared
  - 7-character password → error, no file
  - type `- see [[Alice]]` in a journal → page *Alice* appears in the pages list
  - remove that reference → *Alice* removed + alert
  - give *Alice* own content, then remove the reference → *Alice* stays
  - edit a linked reference on *Alice* → the journal's block changes
  - rename *Alice* → *Alicia* → every journal now says `[[Alicia]]`
  - `Esc`, `←`, `↓` twice, `Enter`, type → a journal two days back; a day passed over empty is not kept
  - 5 pages, a list 3 rows high → 3 names loaded, the 5th page still reachable with `↓`
- **Render tests** with ratatui's `TestBackend` for each screen, including terminals of any size (down to 0×0).
- Passwords are wiped from memory after use (`zeroize`).

## Known limits
- **Today is fixed at start.** Leave the app open past midnight and "today" is still the day it started.
- **One password copy we can't wipe.** Our own copies are wiped, but handing the password to SQLCipher goes through a short-lived string inside the SQLite library.
- **Selection can't cross sections.** Each section (own blocks, each linked reference) selects on its own.
- **No auto-bullet.** `Enter` starts a plain new line; you type `- ` yourself. A line without it continues the block above.

## Not in this spec
Full-text search UI, block references `((id))`, `#tags`, case-insensitive `[[` autocomplete, page delete, own text editor.

## Docs to update
- `docs/concepts.md`: words table, data rules.
- `docs/manual.md`: screens, modes, keys, config file.
