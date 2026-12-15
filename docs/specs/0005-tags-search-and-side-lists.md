# 0005 — Tags, search, and the side lists

Status: built. Where the code differs from a decision below, it is listed under *Built differently*.

## Goal
- The side lists are easier to use: the journals list has no useless rows and a fixed width; the pages list is easy to read when names wrap.
- `#name` is a page link, like `[[name]]`, as in Logseq.
- Typing a link suggests existing pages.
- `f` searches the whole graph: page names and the text of every block.

## Words
| Word | Meaning |
|---|---|
| **Link** | `[[name]]` or `#name` inside a block. Both are a reference to the page *name*, the same thing for everything in the app (reference index, linked references, rename). |
| **Tag** | A link written as `#name`. |
| **Suggestions** | The small list of page names that opens while you type a link. |
| **Search** | The screen `f` opens. |
| **Search index** | A table inside the encrypted database that makes text search fast. SQLite's FTS5. |

## Decisions

### Journals list (left)

1. **No days after today.** The list starts at today and goes back.
   - Why future days showed: the list started at the newest written journal when that was later than today (probably a scheduled entry from the Logseq import), and showed every empty day in between.
   - **Journals dated after today are left out of the list,** written or not. They are still reached through search, links and linked references.

2. **Fixed width.** The journals column is as wide as a date needs: `▶ 2026-12-06` plus its border, 14 columns. It no longer changes with *Page width*.
   - *Page width* then shares only what is left after the journals column between the page and the pages list. Its meaning stays "how much of the room the page gets".
   - Full screen, and terminals too narrow for three columns, behave as today.
   - The graphs list, shown in the journals column, keeps its own width as today (graph names are not dates).

### Pages list (right)

3. **Each name starts with `#`, and wrapped rows are indented.** The first row of a name has `# ` before it; the rows after it line up under the name, past the `#`. Each name stands out, wrapped or not:
   ```
   ▶ # A page with
       a long name
     # Bob
     # Groceries for
       the week
   ```
   - The `#` is drawn, like the `- ` of a block. It is not part of the name.
   - It costs 2 columns on every row. With *Wrap the pages list* off, names are cut with `…`, after the `#`.

### `#` tags

4. **`#name` is a link to the page *name*,** exactly like `[[name]]`. It creates the page, appears in the reference index and in linked references, opens with `Ctrl-]` or a click, and is rewritten by rename and merge.
   - **Names with spaces** are written `#[[name with spaces]]`, as in Logseq.
   - **Where a tag starts:** `#` at the start of a line or after a space, followed by a character that is not a space. So `# Heading` is not a tag, and neither is `a#b` or the `#` in `https://x.org/#top`.
   - **Where a tag ends:** at a space or the end of the line. Punctuation at its end is not part of it: `#tag,` and `#tag.` are the tag "tag" (the characters `, . ; : ! ? ) ] }`). This rule is our own choice. Logseq's source could not be checked, so an imported graph may link a few tags differently than Logseq did.
   - Inside code (`` `#x` `` and fenced code) a `#` is plain text, as `[[x]]` is today.

5. **Rename writes each link back the way it was written.** Renaming *Alice* to *Alicia* turns `#Alice` into `#Alicia` and `[[Alice]]` into `[[Alicia]]`. A tag whose new name has a space becomes `#[[Alicia Smith]]`.

6. **No update of existing databases.** Nothing has been released, so there is no code to bring an older database up to date. The search index (13) is part of the schema of every database created from now on. A database created before this spec has no index and its `#tags` are not links: it has to be created again (for a Logseq graph: import it again).

### Suggestions while typing a link

7. **Typing `[[` or `#` opens suggestions below the cursor.** As you type the name, the list narrows. Up to 6 names are shown.
   ```
   - call [[Ali
            ┌───────────────┐
            │ ▶ Alice       │
            │   Alicia Keys │
            │   + New page  │
            └───────────────┘
   ```
   | Key | Action |
   |---|---|
   | `↑` / `↓` | choose |
   | `Enter` or `Tab` | write the chosen link and close: `[[Alice]]`, `#Alice`, or `#[[Alicia Keys]]` |
   | `Esc` | close; what you typed stays as it is |
   | anything else | keeps typing; the list follows |

   - **`+ New page`** is always last: it writes the link with exactly what you typed, which creates that page on save, as typing a link does today.
   - The list closes by itself when the cursor leaves the link (`]]`, a space after a tag, a cursor move, a click).
   - **Order:** names that start with what you typed first, then names that contain it; shorter names first within each. Journals are included, after pages.
   - With nothing typed yet (just `[[`), the list shows the pages you opened most recently this session.
   - `Esc` closing the list does not also leave EDIT mode. A second `Esc` does.

### Search (`f`)

8. **`f` in NAV mode opens search,** from any column. (In EDIT, `f` is a letter; `Ctrl-F` stays full screen.) It covers the graph you are in.
   - **The key can be changed** on the options screen (*Search key*) or in `config.toml`:
     ```toml
     [keys]
     search = "f"
     ```
     It is a plain letter, used in NAV mode only, so it can't be one NAV already uses (`r`, `g`, `o`).
   ```
   ┌ Search ───────────────────────────────────────────┐
   │ > coffee al                                       │
   │                                                   │
   │ Pages                                             │
   │       Coffee                                      │
   │       Coffee beans and where to buy them in th…   │
   │       2026-11-03  Tuesday, Nov 3rd                │
   │       ↓ more pages                                │
   │                                                   │
   │ Text                                              │
   │ ┌───┐ 2026-12-06                                  │
   │ │ ▶ │ … morning coffee with [[Alice]] at the      │
   │ │   │ corner, then a walk along the river and     │
   │ └───┘ back home before the rain…                  │
   │       Groceries                                   │
   │       - coffee, oat milk, apples                  │
   │       ↓ more text                                 │
   └ ↑↓ choose · Enter open · Esc close ───────────────┘
   ```
   (Matching letters are highlighted on screen; the drawing can't show it.)
   - **The chosen result is marked in a gutter on the left.** Every result (and every `↓ more` row) starts 6 columns in. That gutter is empty, except beside the chosen result: there it holds a narrow box as tall as the result, with `▶` on its middle row. A text result takes up to 4 rows (its page and up to 3 rows of text), so the box shows at once which rows belong to the choice.
   - **Nothing moves when the choice moves:** the gutter is always there, and the box is drawn inside it, not around the text.
   - **Short results:** a box needs 3 rows. A result of 2 rows gets `┌ ▶ ┐` and `└───┘`; a result of 1 row (a page, a `↓ more` row) gets just `▶`, in the same column as in the box.
   - **Names never wrap or run over the edge** in search: a page name too long for the row (a page result, or the page above a text result) is cut with `…`.

9. **Pages: 3 results at a time.** Page names that contain what you typed, best first (exact, then starts with, then contains). Typos are not matched: `Alcie` does not find `Alice`.
   - **Journals match their dates in words.** A written journal matches `2026-11-03`, `nov 3`, `3 nov`, `november`, `tuesday`, `2026-11`. Only journals that have text are found, never empty days. Shown as the date and the date in words.

10. **Text: 5 results at a time.** Blocks whose text contains every word you typed, anywhere in the graph.
    - Each result shows the page it is on (for a journal: its date), then up to **3 rows** of the block, cut so the **first match** is in view: text before it is cut with `…` if the block is long. The rest of the block is not shown.
    - **Every matching part is highlighted** within those rows. Not all words have to be visible; the first match always is.
    - Order: blocks with the words next to each other, as typed, first; then the rest by how well they match (FTS5's ranking); newer journals win a tie.

10a. **More results, a page of them at a time.** Below each part there is a `↓ more pages` / `↓ more text` row when there are more. Choose it with `↓` and press `Enter`: the next 3 pages (or 5 text results) are added below the ones shown, and the choice moves to the first new one. The row is not there when nothing more matches.

10b. **Nothing found is said plainly.** A part with no results says so: `No pages found` / `No text found`. Never an empty part.

11. **Keys in search:**
    | Key | Action |
    |---|---|
    | typing | the results update as you type |
    | `↑` / `↓` | choose a result, through pages and then text, including the `↓ more` rows. The list scrolls to keep the choice in view. |
    | `Enter` | open it. A text result opens its page with the cursor at the match, in EDIT mode. On a `↓ more` row: load more. |
    | `Esc` | close; nothing changes |

    The results come from the database worker, so typing never waits for them. A slow answer to an old query is thrown away when a newer one exists.

12. **Short queries:** text search needs at least 3 characters (that is how the search index works, see 13). With 1 or 2 characters only page names are searched, and the text part says "Type 3 or more letters to search text".

### The search index

13. **One FTS5 table for block text, inside the encrypted database.** It holds no copy of anything outside the database, so the rule "no plaintext journal data outside the database" holds. FTS5 is already part of our SQLCipher build (checked in `libsqlite3-sys` 0.38.2: `SQLITE_ENABLE_FTS5`).
    - **Tokenizer `trigram`:** it finds any part of a word (`ffee` finds `coffee`), in any language, and matches case-insensitively. Its limit is the 3-character minimum (12).
    - **Kept up to date by the database itself** (triggers on the block table), in the same transaction as every save, import, rename and merge. The index can't fall behind the text.
    - **Page names** are few enough to search without an index; journal dates in words (9) are made from the date when searching, not stored.
    - **There from the start:** created with the database (6).
    - **Cost:** the trigram index is about as large as the text itself or larger. For the 21 MB import used in 0002 the file grows by that order. To be measured when built.

## Settled
- `#` tags count as links everywhere `[[ ]]` does.
- Search is one screen for pages and text, on `f` in NAV; the key can be changed.
- The index lives inside the encrypted database.
- Journals dated after today are not in the journals list.
- The pages list shows `# ` before each name and indents wrapped rows.
- Search shows 3 pages and 5 text results, with `↓ more` rows to load more.
- Names in search are cut with `…`, never wrapped.
- The chosen search result is marked by a box in a left gutter, so the text never moves.
- No typo matching. No results is said plainly.

## Built differently
- **7, order of suggestions:** the name itself first, then names that start with what was typed, then names that contain it; shorter first. Journals come after pages, matched by their date in words as in search.
- **7, `+ New page` on a `#tag`:** it leaves the text as typed (it is already a tag). On `[[name` it adds the `]]`.
- **7, when the list opens:** after a key that types or deletes. Moving the cursor into a half-typed link does not open it.
- **9, page names:** asked for later. A name matches if it contains every word typed, in any order (`amazon orders` finds *Orders from amazon*), not only the query as one piece. The same lookup feeds the link suggestions.
- **9, journals:** a word matches if the date as written, the month or the weekday starts with it, or it is the day's number (`3`, `03`, `3rd`).
- **10, a text result's journal** is shown by its date only (`2026-12-06`); the date in words is shown in the Pages part.
- **13, cost of the index:** not measured yet.

## Import
Spec 0002 said a bare `#tag` stays text "until log-vault supports tags". It is a link now, also in imported graphs. The importer needed no change: it finds and renames links through `lv-core`, so tags follow the same case merging and journal renaming as `[[ ]]`. Its tests now cover tags.

## Added later: rename a graph
Asked for after the review. Built.
- In the graphs list, `r` on a graph turns its row into a name field holding the current name. `Enter` renames, `Esc` cancels.
- An empty name gives "Enter a name"; a name another graph has gives "That name is already used". Both show under the list, and the field stays open.
- Only the graph's name changes. Its pages, links and search index are stored under the graph's id, so nothing else is written.
- The list is A→Z, so the renamed graph may move; it stays selected. If it is the open graph, the status bar shows the new name.

## Added later: name the imported graph
Asked for after the review. Built. It replaces two rules of spec 0002: the graph was named after the file (`name (2)` if taken), and a new database got both a first graph and the imported one.
- With `--import`, the unlock form has a **Graph** field. It starts with the file's name and can be changed. The line `Import  file → new graph "name"` follows what is typed.
- **No database yet:** the create form's *Graph* field (it was always there) names the imported graph. The import fills the database's first graph. Only one graph is made.
- **A database exists:** the open form gets the *Graph* field too. The import makes a new graph with that name.
- **Name in use:** refused with "That name is already used". The form stays, nothing is written. No more `name (2)`.
- **File can't be imported:** with no database yet, none is created and the form says why. An existing database opens as it was and the status bar says why (as before).
- In code: the import is part of unlocking (`OpenDb` / `CreateDb` carry the file), not a second step after it. `lv-store` has `import_graph(name, pages)` for a new graph and `import_into(graph, pages)` for an empty one.

## Still open
Nothing.

## Size
Large. Built in steps, each with tests: journals list and widths (1–2) → pages list (3) → `#` tags and rename (4–5) → search index (13) → search screen and its key (8–12) → suggestions (7).

## Not in this spec
Block references `((…))`, search across graphs, search filters (only journals, a date range), `#tags` with colours or a tag list.

## Docs to update when built
- `docs/manual.md`: tags, suggestions, the search screen and its keys, the fixed journals column.
- `docs/concepts.md`: links and tags, rename, the search index (why trigram, why triggers, why inside the database), journal list rules.
- `docs/architecture.md`: the search index in `lv-store`.
