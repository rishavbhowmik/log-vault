# 0002 — Import a Logseq graph (EDN first)

## Goal
Bring a graph exported from Logseq into log-vault, so an existing journal can move here.

Logseq exports in several formats. We will support more than one over time, like Logseq does. **This spec does one: Logseq's file-graph "Export graph → EDN".** It is built so that each later format only adds a reader.

Research behind this spec: `docs/vendor/edn-resarch.gpt.md`. It is a summary of Logseq's source, not a capture of a real export, so a real export has the final word (see *Before you start*).

## Words
| Word | Meaning |
|---|---|
| **EDN** | A text data format with Clojure syntax. Logseq's EDN export uses it. |
| **Export file** | The `.edn` file Logseq writes. |
| **Reader** | Turns one export format into the *common shape*. One reader per format. |
| **Common shape** | Pages, in file order, each with blocks as `lv_core::Block` (depth + content). Format-independent. |
| **Importer** | Writes the common shape into a new log-vault graph. Shared by all readers. |

## Scope
**In:** Logseq **file-graph** EDN export, i.e. the file starts as `{:version 1 :blocks …}`. This is what the user's Logseq produces: confirmed by a real export, `docs/vendor/sample.edn`.

**Detected and refused with a clear message:** Logseq **DB-graph** EDN exports (newer, database-based Logseq). They come in two shapes (datoms, and nested `:pages-and-blocks`) with entity ids, `[[UUID]]` references and typed properties. They need their own spec.

**Out:** see *Not in this spec*.

---

## Decisions
Each one has its reason, so it isn't undone by accident.

1. **Our own EDN reader, in a new crate `lv-edn`.** `docs/vendor/edn.rs` is reading material only: no copied text, no dependency. It has no license header, and it pulls in five crates (bigdecimal, num-bigint, ordered-float, uuid, itertools) we don't need. `lv-edn` has **no dependencies**.
2. **The reader keeps tags as written, without checking them.** `#uuid "…"` and `#inst "…"` are kept as `Tagged(name, value)`. A file-graph import never uses uuids or timestamps, so checking them could only fail an import for nothing.
3. **Readers live in a new pure crate `lv-import`** (depends on `lv-core`, `lv-edn`, `chrono`). No I/O, no database. It turns file text into the common shape. Future formats are new modules here.
4. **Import always creates a new graph,** named after the export file (`logseq_export.edn` → `logseq_export`). If that name is taken: `logseq_export (2)`, `(3)`, …. It never merges into an existing graph, so importing twice gives two graphs and nothing is overwritten.
5. **One transaction.** The whole import is written or nothing is. A failed or interrupted import leaves the database as it was.
6. **The file is read normally** (`std::fs::read_to_string`), all at once. It is already a plaintext file on disk; streaming wouldn't change that. Import writes nothing to disk except into the database.
7. **Page names: the first spelling wins.** Logseq treats `[[Rust]]` and `[[rust]]` as one page; log-vault treats them as two. During import, names are compared in lower case. The first spelling met, in file order, becomes the page's name, and every later spelling is rewritten to it in the text. File order makes this the same every time. (Details: step 3 below.)
8. **Journals are always `YYYY-MM-DD` in log-vault, and import converts to it.** Whatever date format Logseq used for journal titles (`Dec 6th, 2026`, `06-12-2026`, …), every imported journal page and every reference to it becomes `2026-12-06`. Month names never appear after import. (How the format is found: step 4.)
9. **Text is kept, not interpreted.** `#tag`, `((block-uuid))`, `TODO`, `SCHEDULED:`, embeds and so on stay as written. log-vault doesn't understand them yet; plain text is lossless and can be converted later. Two of them already work as references, for free: `#[[multi word]]` and `[label]([[page]])` both contain `[[…]]`.
10. **Properties are written back as text.** Logseq's exporter takes `key:: value` lines out of the content and puts them in a separate map. If we ignored the map, they would be lost. They come back as `key:: value` lines (step 5).
11. **Imported text goes through the editor's own format.** Each page is rendered to text and parsed back (`lv_core::render` then `lv_core::parse`) before it is stored. What is stored is then exactly what the editor would store for that text, so **opening and saving an imported page changes nothing**. Without this, a content line starting with `- ` would silently split into a new block the first time the page is saved.
12. **Started from the command line,** not by typing a path in the TUI (paths are never typed in the TUI). `log-vault --import <file.edn>` opens the normal unlock screen; after unlocking, the import runs, then the new graph opens.

---

## How it fits together
```
export.edn ──read file──▶ text
   │  (worker thread, spinner "Importing…")
   ▼
lv_edn::parse(text) ──▶ Value                    (lv-edn: any EDN)
   ▼
lv_import::logseq::read(&Value) ──▶ Imported     (lv-import: Logseq shape → common shape)
   ▼
Db::import_graph(name, &Imported) ──▶ new graph  (lv-store: one transaction)
   ▼
editor opens the new graph on today's journal + alert with counts
```

---

## Part 1 — `lv-edn`: reading EDN

### What it reads
Everything in the EDN spec (https://github.com/edn-format/edn), plus the extras Logseq's printer and reader use:

| Input | Value |
|---|---|
| `nil`, `true`, `false` | `Nil`, `Bool` |
| `42`, `-17`, `+5` (fits `i64`) | `Int(i64)`. Millisecond timestamps need 64 bits. |
| `1.5`, `-2e3`, `##Inf`, `##-Inf`, `##NaN` | `Float(f64)` |
| `12N`, `1.5M`, `1/2`, an integer too big for `i64` | `BigNum(String)`, the text as written. Never an error. |
| `"…"` with `\" \\ \n \t \r \b \f \uXXXX` | `Str`. A surrogate pair in `\u` escapes becomes one character; a lone surrogate becomes `U+FFFD`. Any other escape: error. |
| `\a`, `\newline`, `\space`, `\tab`, `\return`, `\formfeed`, `\backspace`, `\uXXXX` | `Char` |
| `foo`, `ns/foo`, `/` | `Symbol(Name)` |
| `:foo`, `:ns/foo` | `Keyword(Name)` |
| `( … )` | `List(Vec)` |
| `[ … ]` | `Vector(Vec)` |
| `{ … }` | `Map(Vec<(Value, Value)>)`, in file order |
| `#{ … }` | `Set(Vec)`, in file order |
| `#:ns{ … }` | `Map`, where each key that is a keyword or symbol without a namespace gets `ns`. A key written `:_/k` gets no namespace. |
| `#name value` (any other `#` + symbol) | `Tagged(Name, Box<Value>)`. This includes `#uuid` and `#inst` (decision 2). |
| `#_ form` | the form is skipped |
| `; …` to end of line | comment |
| space, tab, `\n`, `\r`, `\f`, `,` | whitespace |

`Name` is `{ ns: Option<String>, name: String }`.

**Errors** (each with 1-based line and column, counted in characters):
- unexpected end of input (inside a string, list, vector, map, set, or after `#`)
- an unexpected character (e.g. a stray `)`)
- a map with an odd number of forms
- a duplicate key in a map, or a duplicate value in a set. Equality is structural; floats compare by bits.
- bad number (`012`, `1.2.3`), bad symbol or keyword (`::foo`, `:a/`, `a/b/c`), unknown escape
- nesting deeper than **1,024** levels. This is a limit, not a crash. One Logseq outline level uses 2 (a map and its children list), so this allows 512 outline levels.
- more than one value at the top level, when one is expected

### API
```rust
pub fn parse(text: &str) -> Result<Value, Error>   // exactly one value; blank input is an error
impl std::fmt::Display for Value                   // prints valid EDN; parse(&v.to_string()) == Ok(v)
impl Value {
    pub fn get(&self, key: &str) -> Option<&Value>  // map lookup by keyword, key written "ns/name" or "name"
    pub fn items(&self) -> Option<&[Value]>                    // List or Vector, same thing to Logseq
}
pub struct Error { pub line: usize, pub column: usize, pub message: String }  // Display: "line 3, column 7: …"
```
Floats print so they read back as floats (`1.0`, not `1`). The printer is used for tests and for property values (Part 2, step 5).

### Tests (`lv-edn`)
One `#[test]` per line. Keep them short.
1. **atoms**: `nil true false 0 -17 +5 1.5 -2e3 ##Inf 12N 1.5M 1/2 9223372036854775808` (that last one becomes `BigNum`)
2. **strings and chars**: every escape above, a multi-line string, `;` inside a string, the escape pair `\ud83d\ude00` (written with backslashes in the EDN text) becomes one emoji `😀`, a lone `\ud83d` becomes `U+FFFD`, all named chars
3. **symbols and keywords**: with and without namespace, `/`; errors for `::foo`, `:a/`, `a/b/c`, `012`
4. **collections**: empty and nested `[[] ({}) #{}]`; `[1,2,3] == [1 2 3]`; odd map, duplicate key, duplicate set value are errors
5. **tags**: `#uuid "x"` and `#inst "2026-12-06T15:21:15.178-00:00"` read as `Tagged`; `#foo/bar [1]` is kept; `#:block{:content "a" :_/x 1}` gives `:block/content` and `:x`; `#_ 1 2` reads as `2`
6. **errors carry line and column**: e.g. `"[1\n 2 )"` reports line 2, column 4
7. **depth limit**: 100,000 `[` is a clean error, not a stack overflow
8. **property tests**: (a) any string either parses or returns an error, never panics; (b) for generated values, `parse(&v.to_string()) == Ok(v)`
9. **the samples parse**: `docs/vendor/sample.edn`, `docs/vendor/file-graph.edn` and `docs/vendor/db-human.edn`, copied into `crates/lv-edn/tests/`, both parse. Together they cover `#uuid`, `#inst`, sets, `nil`, mixed lists and vectors, namespaced keywords, and integers beyond 32 bits (`1796570475543`).

---

## Part 2 — `lv-import`: Logseq file-graph EDN to the common shape

### The shape we read
```clojure
{:version 1
 :blocks ( {:block/id #uuid "…"            ; a PAGE (despite the key name)
            :block/page-name "Demo"
            :block/properties {:tags #{"notes"}}   ; or nil
            :block/children ( {:block/id #uuid "…"          ; a BLOCK
                               :block/content "TODO Read #rust"
                               :block/properties {:owner #{"Rishav"}}  ; or nil
                               :block/format :markdown
                               :block/children [ … ]} … )} … )}
```
- Lists and vectors are mixed in real output: accept both, everywhere (`Value::items`).
- `:block/properties` can be `nil`, missing or `{}`. `:block/children` can be missing or empty.
- Unknown keys are ignored.

### The common shape
```rust
pub struct Imported {
    pub pages: Vec<ImportedPage>,  // file order, one per final page name
    pub skipped: usize,            // pages that couldn't be read (no name), see step 1
}
pub struct ImportedPage {
    pub name: String,              // final name: valid, a date for journals
    pub blocks: Vec<lv_core::Block>,  // already normalised (decision 11)
}
pub fn read(text: &str) -> Result<Imported, ImportError>  // lv_import::logseq
```
`ImportError` messages, shown to the user as they are:
- `Not EDN: line 3, column 7: …` (from `lv-edn`)
- `This is a Logseq DB-graph export. Only file-graph exports can be imported for now.`: the root has `:logseq.db.sqlite.export/graph-format`, `:logseq.db.sqlite.export/export-type`, `:datoms` or `:pages-and-blocks`
- `Not a Logseq EDN export`: anything else that isn't `{:version 1 :blocks …}`

### Steps
**1. Walk the tree.** For each page in `:blocks`, in order: its name is `:block/page-name` (a string). A page without one is skipped and counted in `skipped`. Its blocks are `:block/children`, walked depth-first: depth 0 for the page's children, +1 per level. Each block's content is `:block/content` (missing or not a string → `""`), with `\r\n` turned into `\n`.

**2. Collect every name, in file order:** each page name as met, and, inside each page, every `[[reference]]` in each block's content (top to bottom, left to right), plus `[[…]]` written by step 5 for property values. References are found with `lv_core::ref_spans`, so code is skipped exactly as in the editor.

**3. Choose one spelling per name.** The key is the name in lower case (`str::to_lowercase`). The first spelling met for each key is kept. Example: pages `Rust`, then a block says `[[rust]]` and another `[[RUST]]` → one page *Rust*.

**4. Find the journals.** Logseq names journal pages with a date format chosen in its settings, and the export doesn't say which. So:
- Try every format in the table below on every chosen spelling. A name **matches** a format if it parses as a real date and formatting that date back gives the same name (compared in lower case). This round trip stops accidental matches.
- Pick the **one** format with the most matches. A tie goes to the earlier format in the table. Only names matching that format become journals, named `YYYY-MM-DD`. (One format per file, so `03-04-2026` can't be both March 4 and April 3.)
- Names already in `YYYY-MM-DD` are journals anyway (log-vault's own rule).

Logseq's journal title formats, in the order Logseq tries them (`do` = `1st`/`2nd`/`3rd`/`4th`…, `MMM` = `Dec`, `MMMM` = `December`, `E`/`EEE` = `Sun`, `EEEE` = `Sunday`; English names):
```
do MMM yyyy         do MMMM yyyy        MMM do, yyyy        MMMM do, yyyy
E, dd-MM-yyyy       E, dd.MM.yyyy       E, MM/dd/yyyy       E, yyyy/MM/dd
EEE, dd-MM-yyyy     EEE, dd.MM.yyyy     EEE, MM/dd/yyyy     EEE, yyyy/MM/dd
EEEE, dd-MM-yyyy    EEEE, dd.MM.yyyy    EEEE, MM/dd/yyyy    EEEE, yyyy/MM/dd
dd-MM-yyyy          MM/dd/yyyy          MM-dd-yyyy          MM_dd_yyyy
yyyy/MM/dd          yyyy-MM-dd          yyyy-MM-dd EEE      yyyy-MM-dd EEEE
yyyy_MM_dd          yyyyMMdd            yyyy年MM月dd日
```
✅ Checked against Logseq's source on 2026-12-06 (`built-in-journal-title-formatters`); saved in `docs/vendor/logseq-journal-formats.md`. The first draft of this table missed `yyyy-MM-dd EEE` and had another order.

Implement this as a small formatter and parser of our own for these tokens (`yyyy MM dd do MMM MMMM E EEE EEEE` and literal text). chrono's `%`-formats can't parse ordinals like `6th`.

**5. Write properties back as text.** For a block's `:block/properties` map, add one line per entry, after the content, in map order:
- key: the keyword's name without namespace (`:owner` → `owner`)
- skip keys `id` and `collapsed` (Logseq internals, not your text)
- value:
  - a string → as is
  - a set, list or vector → each item as a reference, joined by `, `: `#{"Rishav" "Bob"}` → `[[Rishav]], [[Bob]]`. (In Logseq, these values *were* page references.) A non-string item is printed as EDN instead.
  - anything else → printed as EDN (`3`, `true`, `:foo`)
- line: `key:: value`

A **page's** properties become a first block made of these lines, before the page's own blocks.

Step 5 runs before step 2 collects names, so names in properties count too.

**6. Rewrite every reference** to its final name: the chosen spelling, or the journal date. `[[rust]]` → `[[Rust]]`; `[[Dec 6th, 2026]]` → `[[2026-12-06]]`. Code stays untouched. This needs a new `lv_core::map_refs(content, |name| -> Option<String>)`. Write `rewrite_refs` on top of it, so both share one implementation.

**7. Fix names log-vault can't hold.** A final name must pass `lv_core::is_valid_name`. Replace `[` with `(` and `]` with `)`, line breaks with a space, and trim. If it is empty: `Untitled`, `Untitled (2)`, … Do this before step 6, so references follow.

**8. One page per final name.** Pages whose final names are equal (`Rust` and `rust`, or `Dec 6th, 2026` and `2026-12-06`) become one page. Its blocks are the first page's, then the next page's, and so on, in file order, like a merge. The page sits at the position of its first appearance.

**9. Clean up and normalise.**
- Drop blocks with empty content (after trimming) that have no children. Logseq leaves many of these behind.
- Turn each page into text and back: `blocks = parse(&render(&blocks))` (decision 11).
- A page with no blocks left stays in the list. The importer stores nothing for it, and it exists only if something references it.

### Tests (`lv-import`)
Fixtures live in `crates/lv-import/tests/`: the two samples from `docs/vendor/` (`file-graph.edn`, `db-human.edn`) plus small hand-written `.edn` files for each case below. Never real journal text.
0. **`sample.edn` (the real export)** imports as:
   - page `2026-12-06` (from `Dec 6th, 2026`) with text `- abcded g\n- [[p1]] page 1\n- [[p2]] page 2\n- [[2026-12-05]] was yesterday`: the reference `[[Dec 5th, 2026]]` is rewritten, and the empty last block is dropped
   - `2026-12-05`, `p1` and `p2` are not in the export (Logseq only exports pages that have a file), but exist after import because they are referenced
   - `Contents` (Logseq's built-in page, here only an empty block) has nothing left, so it is not stored
   - the page also carries `:block/format` (unknown key at page level): ignored
1. **`file-graph.edn`** reads into the expected pages and blocks, including `TODO … SCHEDULED:` kept as text and `owner:: [[Rishav]]` written back
2. **lists and vectors mixed**, properties `nil` / missing / `{}`, children missing: all read
3. **first spelling wins**: page `Rust`, then `[[rust]]` and `[[RUST]]` in blocks → one page `Rust`, every block says `[[Rust]]`; `` `[[rust]]` `` in code is untouched
4. **journals**: `Dec 6th, 2026` and `[[dec 6th, 2026]]` → page `2026-12-06`, references rewritten; a page `Dec 6th` (no year) stays a page; a file with both `03-04-2026` and `13-04-2026` picks `dd-MM-yyyy` for both
5. **merge**: pages `Notes` and `notes` → one page, blocks in file order
6. **names**: page `a[b]` becomes `a(b)`; a nameless page is skipped and counted
7. **normalisation**: a block whose content has a line `- not a bullet` → stored exactly as `parse(render(…))` gives; the round trip changes nothing more (`parse(render(x)) == x` for every imported page)
8. **refused**: a DB-graph datoms root, `db-human.edn` (a `:pages-and-blocks` root), `{:version 2}`, and `[1 2]` each give the right message
9. **property test**: random file-graph trees (names from a small set with case variants, contents mixing references, code and plain text) never panic, and every output page name is valid and unique
10. `lv_core::map_refs` agrees with `extract_refs` (like the existing `rewrite_refs` property test), and `rewrite_refs` still passes its tests

---

## Part 3 — `lv-store`: writing an import

```rust
pub fn import_graph(&mut self, name: &str, imported: &Imported) -> Result<ImportOutcome>
pub struct ImportOutcome { pub graph: GraphInfo, pub pages: usize, pub blocks: usize }
```
(`lv-store` gets `Imported` from `lv-import`, or takes `&[ImportedPage]`. Choose whichever keeps the dependency direction clean: `lv-import` must not depend on `lv-store`.)

- One transaction: create the graph (with the free name per decision 4), then each page with `ensure_page`, then its blocks through the existing `write_blocks` with no old blocks (it inserts and indexes). Then `sweep` all pages with no open page.
- References to pages that aren't in the export (Logseq doesn't export pages that exist only through references) create those pages, as usual.
- Call `debug_check` at the end, like every other write.
- If writing gets slow for big graphs, switch the inserts in `write_blocks` to `prepare_cached`. Measure first; don't guess.

### Tests (`lv-store`)
1. **import then integrity**: an `Imported` with journals, nested blocks, references to missing pages and an empty page → `check_integrity` passes; counts match; referenced-only pages exist; the empty unreferenced page doesn't
2. **name taken**: importing twice into the same database gives `X` and `X (2)`; the first graph is unchanged
3. **nothing on failure**: an import that fails half-way (e.g. force an error by passing an invalid name to a test-only hook, or by importing into a read-only folder as in `quit_works_even_when_saving_fails`) leaves the graph list as it was
4. **opening and saving changes nothing**: for each imported page, `save_page(load_page(…) as text)` returns `Outcome::default()`

---

## Part 4 — the app

- **Command line:** `log-vault [--import <file.edn>] [<database>]`. Parse it by hand, without a new crate. `--import` without a file prints a one-line usage message and exits. The import path is resolved (`~/` expanded) when the app starts.
- **Say it before it happens:** with `--import`, both database screens show one more line under the form, so you know what unlocking will do:
  ```
     Database  ~/.local/share/log-vault/log-vault.db
     Password  [ ••••••••                     ]

     Import    ~/Downloads/sample.edn → new graph "sample"
  ```
- **When:** after the database is unlocked or created and the editor has opened, the app sends `Effect::Import { path }`. The spinner says `Importing…`.
- **Backend:** read the file, `lv_import::logseq::read`, `Db::import_graph`, set it as the last graph used, and reply like `OpenGraph` (a new session on the new graph's today journal).
- **Result:** the editor shows the new graph, and the status bar says `Imported 312 pages, 4,210 blocks into "logseq_export"`. Pages = pages stored after import, including those created by references. With skipped pages it adds `, 2 pages skipped (no name)`.
- **Errors** are alerts in the status bar; the current graph stays open, and nothing was written:
  - the import error message (Part 2)
  - file can't be read: `Can't read <path>: <reason>`. When the reason is permission denied, add: `macOS blocks terminal apps from Downloads, Desktop and Documents. Move the file, or allow your terminal in System Settings → Privacy & Security → Files and Folders.`
  - not UTF-8: `Can't read <path>: not a text file`
- The UI never freezes: everything above runs on the worker.

### Tests (flows)
1. **import from start**: start the harness with an import path to a fixture, create a database → the editor is on the imported graph, the alert has the counts, the journals list shows the imported dates, and a page with linked references shows them
2. **bad file**: a missing file and a DB-graph export → an alert with the message, the graph list unchanged

---

## Build order
Finish each step with `cargo test` green and clippy clean before the next.
1. `lv-edn` with its tests.
2. `lv_core::map_refs` (+ `rewrite_refs` on top of it).
3. `lv-import`: journal format parser/formatter first (with its tests), then `logseq::read`.
4. `lv-store::import_graph`.
5. App: command line, effect, messages, flow tests.
6. Docs (below).

New dependencies: **none** (`lv-import` uses `chrono`, already in the workspace; `proptest` only in tests, already used).

## Before you start
- **Samples.** Three fixtures, in `docs/vendor/`:
  - `sample.edn`: **a real export from the user's Logseq** (file graph). The reference for what the app writes.
  - `file-graph.edn`: a made-up file-graph export (from the research). It adds properties, nesting, `TODO`, `SCHEDULED:`, block refs, which `sample.edn` doesn't have.
  - `db-human.edn`: a made-up DB-graph export, only used to test the refusal.
  If a later real export differs from *The shape we read*, stop and update this spec first.
- **Logseq's journal format list**, checked as in step 4.

## Known limits
- **File-graph exports only.** DB-graph exports are refused with a message.
- **Journals with non-English month or day names** aren't recognised; they import as normal pages.
- **Block references `((uuid))` stay as text.** Logseq's block ids aren't kept, so they point nowhere here.
- **`#tag` without brackets stays text,** not a reference, until log-vault supports tags. `#[[tag]]` does work.
- **Org-mode blocks** (`:block/format :org`) are imported as text, unconverted.
- **Pages that existed in Logseq only as references** are created only if something still references them.
- **Memory:** the whole file and its parsed tree are in memory during import. Fine for text exports of personal graphs (tens of MB); not designed for more.

## Not in this spec
DB-graph exports, other formats (Markdown folder, JSON, OPML, Roam JSON), assets and attachments, Logseq config and themes, `#tag` and `((block ref))` support, merging into an existing graph, exporting back to Logseq, import from inside the TUI.

## Docs to update when built
- `docs/concepts.md`: an *Import* section: the common shape, first spelling wins, how journals are found, properties as text, why everything goes through the editor's format, why a new graph and one transaction.
- `docs/manual.md`: how to export from Logseq (*Export graph → EDN*), `log-vault --import <file>`, and the error messages.
- `docs/architecture.md`: the two new crates in the crate list.

## Built (2026-12-06): what changed from the plan
- **`Value::get` takes one key**, written `"block/content"` or `"version"`, instead of `(ns, name)`. Shorter at every call. `Value::as_str` was added.
- **The EDN reader is a loop with its own stack,** not recursive functions, so the depth limit can't be defeated by a small thread stack.
- **`Db::import_graph(name, &[(String, Vec<Block>)])`**: plain pages, so `lv-store` doesn't depend on `lv-import`. It also refuses the same page name twice.
- **The import file is checked before the terminal UI starts.** A missing or unreadable file prints the message and exits, before asking for the password. The in-app alert is still there for files that fail later.
- **Keys and mouse wait while an import runs,** so nothing typed lands in the wrong graph.
- **`Untitled` names** skip names the export already uses.
- **Fixtures:** the three samples live once, in `crates/lv-edn/tests/`; `lv-import` and the flow tests read them from there. The small cases are EDN written inside the tests, not separate files.
- **Speed, measured:** a 21 MB export (3,000 pages, 180,000 blocks) imports in 2.5 s in a release build. `prepare_cached` was not needed.
