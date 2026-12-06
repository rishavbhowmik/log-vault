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
 log-vault ──▶ Open database ──Ctrl-N──▶ Create database
                    │                          │
                    ▼                          ▼
             Editor: last graph used    Editor: first graph
```
- No graph picker on start: the editor opens the **last graph used**. That is stored inside the encrypted database.
- Switch graphs from the editor's side panel (`←`, see *NAV mode*).
- Nothing is stored outside the database, so the location is not remembered. Pass it as an argument to skip typing it.

```
log-vault              → Open database, empty location
log-vault <path>       → file exists:  Open database, location filled in
                         file missing: Create database, location filled in
```

## Screen: Open database
```
┌ log-vault ───────────────────────────────────┐
│                                              │
│   Open database                              │
│                                              │
│   Location  [ ~/journal.db                 ] │
│   Password  [ ••••••••                     ] │
│                                              │
│   ✗ Wrong password                           │
│                                              │
│ Enter open · Tab next · ^N new · ^Q quit     │
└──────────────────────────────────────────────┘
```
- `Enter` unlocks → editor on the last graph used, today's journal.
- Wrong password or not a log-vault database → error, password cleared, focus on password.
- `Ctrl-N` → Create database.

## Screen: Create database
```
┌ log-vault ───────────────────────────────────┐
│                                              │
│   Create database                            │
│                                              │
│   Location  [ ~/journal.db                 ] │
│   Password  [ ••••••••                     ] │
│   Confirm   [ ••••••••                     ] │
│   Graph     [ Personal                     ] │
│                                              │
│   ✗ Password must be at least 8 characters   │
│                                              │
│ Enter create · Tab next · ^O open · ^Q quit  │
└──────────────────────────────────────────────┘
```
Creates the database with its first graph → editor on today's journal.
Errors (nothing is created):
- any field empty
- password shorter than 8 characters
- passwords don't match
- a file already exists at the location (never overwrite)
- the folder doesn't exist

`Ctrl-O` → Open database.

Both database screens: `Tab` / `Shift-Tab` move between fields. Single-line `tui-textarea` fields. Passwords masked.

---

## Screen: Editor
```
┌ Personal ──────┬ 2026-12-06 ───────────────────────────┐
│ Journals       │ - Morning                             │
│▶ 2026-12-06    │   - coffee with [[Alice]]             │
│  2026-12-05    │   - read [[Rust book]]█               │
│  2026-12-01    │ - call mom                            │
│ Pages          │                                       │
│  Alice         │ Linked references                     │
│  Rust book     │ (none)                                │
├────────────────┴───────────────────────────────────────┤
│ EDIT · ^B navigate · ^F full screen         ⠋ Saving…  │
└────────────────────────────────────────────────────────┘
```
- **Side panel (1/3):** titled with the graph name.
  - *Journals*: dates with content, newest first. Today is always on top, even if empty.
  - *Pages*: all non-journal pages, A→Z.
- **Page area (2/3):** the open page.
  - Its own blocks, in a multi-line `tui-textarea`.
  - Below them, *Linked references*.
- **Status bar:** mode, key hints, background work, short alerts.

Every page has the same layout, journals included:
```
┌ Personal ──────┬ Alice ────────────────────────────────┐
│ Journals       │ - met at RustConf                     │
│  2026-12-06    │                                       │
│  2026-12-05    │ Linked references                     │
│ Pages          │ 2026-12-06                            │
│▶ Alice         │   - coffee with [[Alice]]█            │
│  Rust book     │ 2026-12-01                            │
│                │   - lunch with [[Alice]] and Bob      │
├────────────────┴───────────────────────────────────────┤
│ EDIT · ^B navigate · ^F full screen                    │
└────────────────────────────────────────────────────────┘
```

### Linked references
- Shows every block in the graph that references this page, with its child blocks. Grouped by source page, newest journal first, then pages A→Z.
- If a block and one of its descendants both reference the page, only the top one is listed (the descendant is shown inside it).
- Blocks of the page itself are not listed.
- **Each listed block is editable in place.** The edit is saved into the source block (e.g. in the journal), not into this page. Only that block and its children are written.
- `↓` on the last line of one section moves into the next. `↑` on the first line moves back. It reads like one document.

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
**EDIT** (default): typing goes to the page area.

**NAV** (`Ctrl-B` from EDIT):
```
│ NAV · ↑↓ select · → or Esc edit · ← graphs · r rename  │
```
- `↑` / `↓` move through the side panel and skip headings. The page area previews the selection.
- `→` or `Esc` → back to EDIT on the selected page.
- `r` on a page → rename (not on journals).
- `←` → the side panel shows the graphs list:
```
┌ Graphs ────────┬ …
│▶ Personal      │
│  Work          │
│  + New graph   │
```
  - `↑` / `↓` select, `→` / `Enter` opens that graph on today's journal. That graph becomes the "last graph used".
  - On *+ New graph* → an inline name field. Errors: empty, or name already used.
  - Arrow keys are the navigation keys on purpose: more NAV actions will come later.

**Full screen:** `Ctrl-F` toggles full screen for the focused section (page area in EDIT, side panel in NAV).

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
- **Page editor: best effort.** The page is one `tui-textarea`, so it only knows text, not block ids. On save, the new text is parsed into blocks and diffed against the last saved blocks:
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
4. **Pages are only created by references.** A page appears the moment a saved block contains `[[name]]`.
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
| Insert a block in the middle | Existing `id`s unchanged. 1 new row. |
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
- Click a side-panel item to open it.
- Click in the page area to move the cursor. Click a `[[reference]]` to open it.
- The scroll wheel scrolls whatever is under the pointer.

Draw the cursor through ratatui (`Frame::set_cursor_position`). Never write raw `crossterm::cursor` commands to stdout: they fight ratatui's renderer.

## Keys
| Key | Where | Action |
|---|---|---|
| `Ctrl-Q` | anywhere | quit (finishes a pending save first) |
| `Tab` / `Shift-Tab` | database screens | next / previous field |
| `Ctrl-N` / `Ctrl-O` | database screens | create / open screen |
| `Ctrl-B` | EDIT | NAV mode |
| `→` / `Esc` | NAV | back to EDIT |
| `←` | NAV | graphs list |
| `r` | NAV, on a page | rename |
| `Ctrl-F` | editor | toggle full screen |
| `Ctrl-]` | EDIT | open reference under cursor |
| `Ctrl-O` | EDIT | back to previous page |

## Config file
`config.toml` in the OS config dir (e.g. `~/.config/log-vault/config.toml`). Optional; built-in defaults if missing.
```toml
[layout]
editor_width_percent = 66

[theme]
accent = "cyan"
border = "darkgray"
error  = "red"
```
Only these keys for now. Unknown keys or bad values → defaults plus a one-line warning.

---

## Code shape (testable)
- **`lv-core` (pure):** block parsing and printing, reference extraction, rename rewriting.
- **`lv-store`:** SQLCipher schema, transactions, the reference index, `check_integrity`.
- **App:** each screen is plain state, changed only by `update(state, event) → effects`. No terminal and no I/O inside.
- **Effects** (unlock, save page, rename…) run on a background worker. Results come back as events.
- **Flow tests** without a terminal, e.g.:
  - wrong password → error, password cleared
  - 7-character password → error, no file
  - type `- see [[Alice]]` in a journal → page *Alice* appears in the side panel
  - remove that reference → *Alice* removed + alert
  - give *Alice* own content, then remove the reference → *Alice* stays
  - edit a linked reference on *Alice* → the journal's block changes
  - rename *Alice* → *Alicia* → every journal now says `[[Alicia]]`
- **Render tests** with ratatui's `TestBackend` for each screen.
- Passwords are wiped from memory after use (`zeroize`).

## Not in this spec
Full-text search UI, block references `((id))`, `#tags`, case-insensitive `[[` autocomplete, page delete, own text editor.

## Docs to update
- `docs/concepts.md`: words table, data rules.
- `docs/manual.md`: screens, modes, keys, config file.
