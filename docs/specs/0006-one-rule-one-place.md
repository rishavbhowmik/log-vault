# 0006 — One rule, one place

Status: partly built. Built: the rule map, its test, the `CLAUDE.md` rules, the Graphs section, the stale-doc fixes, the graph-name merge. Not built: the other merges (they need the decisions under *Still open*).

## Goal
When a rule changes, every part that depends on it moves in the same change. Fewer parts that can move on their own.

## What went wrong
`#tags` became links in `lv-core`. Three things did not move with it: the importer's tests, a table in `docs/concepts.md`, and a statement in spec 0002. Two causes:
1. Rules were written in more than one place, so the places could disagree.
2. Nothing showed the other places at the moment of the change.

## What was surveyed
Every source file, test and lasting doc was read (2026-12-15) and every rule listed: 298 entries before merging duplicates. The survey also listed rules written twice, stale doc statements, and building blocks nobody had named (the plaintext boundary, the effect/reply shapes, start-up order, environment variables, messages, the key map, the schema's no-migration path, crate direction, the test harness).

## Decisions

1. **Remove copies first.** A copy merged into its owner can't drift: the compiler moves every caller. This fixes cause 1 for good. Text rules live in `lv-core`, stored-data rules in `lv-store`.

2. **One map for what remains.** `docs/architecture.md`, *Where rules live*: one table, one row per rule.
   | Column | Holds |
   |---|---|
   | Rule | one sentence |
   | Decided in | the owner first, then the other public items of the same decision |
   | Also written in | every other place the decision is written, each with a kind: `early`, `mirror`, `sql`, `debt` |
   | Tests | tests that fail if the rule changes |
   | Docs | the headings of `concepts.md` and `manual.md` that state it |
   - A row is the smallest thing you would change in one commit.
   - Callers are not listed: the compiler and grep find them.
   - *Also written in* is the debt list.

3. **A test keeps the map true.** `crates/log-vault/tests/map.rs`, standard library only. It fails when:
   - a path, item, test or heading in the map does not exist;
   - a row is misshaped, or two rows have the same owner;
   - a source file is in no row;
   - a public item of `lv-core`, `lv-store`, `lv-import` or `lv-edn` is in no row;
   - a heading of `concepts.md` or `manual.md` is in no row;
   - the number of copies is above `MAX_COPIES` (it should only go down);
   - code or a lasting doc cites a spec;
   - `architecture.md` does not name a crate or a part of the app.
   Each failure is a sentence that says what to do.

4. **Rules for the agent** in `CLAUDE.md`, under *One rule, one place*: read the whole row before changing behaviour; one owner per rule; a copy that stays is listed and tested; new rules, public items and headings go in a row; never loosen the map test; never cite a spec; a new spec says what it overrides; stop and ask when two places disagree; report what moved.

5. **Not built, on purpose:**
   - No rule ids or version stamps in code comments. They are a second thing to keep in step, and they can't see a new copy.
   - No generated files.
   - No check that a doc "contains this text". It bends docs toward holding strings, not being true.

6. **Graphs** have a section of their own in `docs/concepts.md`.

## Why this should hold
- A changed or new public item, file or heading can't be added without touching a row. Touching the row shows its tests and docs.
- The three cases, replayed:
  - *Tags become links:* the new public writer and the new *Tags* heading fail the test until they are in the link row. That row names the importer's tests and the import table.
  - *Import names the graph:* `import_into` fails the test until it is in the graph row. With one graph-name function, the natural thing to write is a call.
  - *Later, page names ignore case:* writing the row "two names are the same when…" shows it has no single owner today (bytes in the store, folded case in the importer).

## What it can't catch
Said plainly, so nobody trusts it for more than it does:
- Whether the places in a row agree. The test proves names exist. Reading the row, and the agreement tests, prove the rest.
- A new copy nobody listed, written inside a private function.
- A false sentence under a real heading.
- Rules written inside SQL text.
- Small changes that add no public item, file or heading. Only the habit in `CLAUDE.md` covers them.
- There is no CI: the test runs when `cargo test` is run.

## Merges: one owner per rule
| # | Rule | Today | Status |
|---|---|---|---|
| 1 | Graph name: trimmed, not empty, not taken | written 4 times in `lv-store` | **built**: one `graph_name` function |
| 2 | The link being typed | `suggest.rs` reads link text its own way and differs from `lv-core` in 4 cases | **built**: `typed_link` moved into `lv-core`, on the same scan as `ref_spans` |
| 3 | Writing a link | written by hand in `suggest.rs`, `editor.rs`, and the importer's property lines | **built** for the importer (it repairs the name with `storable`); the other two still write `[[name]]` by hand |
| 4 | Rename refusals | checked in the store and again in the editor, with other words | **built**: the editor shows the store's error texts; its check stays as an early check |
| 5 | Journal name and date | `is_journal_name` is strict; the editor and search parse dates loosely | **built**: one `journal_date` in `lv-core`, used by all |
| 6 | Month names, weekday names, `3rd` | two identical tables: importer and search | not built (goes with 5) |
| 7 | Config limits and messages | `20..=90` and three messages repeated in `config.rs` and `options.rs` | not built |
| 8 | Numbers inside messages | "8 characters", "3 or more letters" typed beside their constants | not built |
| 9 | Block helpers | the `- ` test and "2 columns per level" written again in `outline.rs` and `editor.rs` | not built |

Copies that stay, each listed in its row: the app's early "name already used" check; the depth clamp in the store and the outline; the importer's name repair; search highlighting; orders written in SQL.

## Decided
These were open: two places disagreed. Each is now decided and built.

(a) **Suggestions follow the link rule.** They are found by the same code that finds links.
   - Inside a fenced code block nothing is a link, and no suggestions open.
   - A single `` ` `` is not code: links work after it, and suggestions open.
   - A `#` tag has no spaces and drops a dot at its end: `#a.` is the tag *a*. After the dot the tag has ended, so nothing is suggested. A name that ends in a dot is written `[[a.]]`.
   - `#a#b` is two tags, *a* and *b*. The text stays as typed; no space is added. (Logseq rewrites text while you type, and that breaks its undo.)

(b) **Brackets in names.** `[[` opens a link and the first `]]` closes it. A single `[` or `]` inside the name is allowed: `[[a]b]]` is the page *a]b*.
   - A name can't hold `[[` or `]]`, start with `[`, or end with `]`. Otherwise `[see [[Rust]]]` would link to *Rust]*. With this, every allowed name reads back as itself; a property test checks it.
   - Spaces just inside the brackets are not part of the name: `[[ abc]]` links to *abc*. The text keeps its space.
   - The importer keeps an allowed name as written. Only a name that is not allowed has its brackets made round. Page names inside property values are repaired the same way.
   - This overrides spec 0001, *References*, where it says a name can't contain `[` or `]`.

(c) **One message per refusal.** The words are written once, on the store's error: `Enter a name`, `That name is already used`, `Names can't hold [[ or ]], or start with [ or end with ]`, `A page can't be renamed to a date`. The editor shows those. In text, `[[]]` is not an error: it is plain text and stays.

(d) **Only `YYYY-MM-DD` is a journal,** everywhere. A page named `2026-1-6` is an ordinary page, also in the journals list and in search.

(e) **A failed import into a new database** is left as it is: the new database stays, with its empty first graph.
