# 0007 — Page names: case and hierarchy

Status: built. Where the code differs from a decision below, it is listed under *Built differently*.

## Goal
- `[[Rust]]`, `[[rust]]` and `#RUST` are one page, as in Logseq.
- It works for every script that has upper and lower case (Latin, Greek, Cyrillic, Armenian, …). Scripts without case, such as Devanagari or Bengali, have nothing to fold and work as today.
- Graph names stay case-sensitive: *work* and *Work* are still two graphs.
- A `/` in a page name makes a hierarchy, as in Logseq: *Projects/log-vault* is a child of *Projects*. The parent page shows its children, and the child shows the way up.
- No new table. The hierarchy is read from the names, through the same `name_key` index.

## Words
| Word | Meaning |
|---|---|
| **Spelling** | A page's name as it is shown: the first spelling written. |
| **Key** | The name in lower case. Two names with the same key are the same page. Never shown. |
| **Hierarchy name** | A name with `/` in it, where every part between the `/`s is not empty and has no space at its ends: `a/b/c`. |
| **Parent** | The name before the last `/`: the parent of `a/b/c` is `a/b`, whose parent is `a`. |
| **Children** | The pages whose name is a parent's name, a `/`, and more: `a/b` and `a/b/c` are children of `a`. |

## Decisions

### One rule, one owner

1. **`lv-core` owns the key:** one function, `name_key(name)`, which lowercases the name with Rust's `to_lowercase` (full Unicode, no new crate). Everything that asks "is this the same page?" calls it. Nothing else lowercases a page name.

### Which spelling is shown

2. **The first spelling written wins.** If `[[Rust]]` creates the page, it is *Rust*, and a later `[[rust]]` links to *Rust*.
3. **Links in text keep the case you typed.** Writing `[[rust]]` never changes into `[[Rust]]` while you write or save.
4. **Opening a link shows the page's spelling.** Clicking `[[rust]]` opens *Rust*, and the title, the pages list and the back history say *Rust*.
5. **A rename changes the spelling.** Renaming *Rust* to *rust* is allowed: it changes only the case, so it never asks to merge. Renaming to exactly the same text is still refused (`That is the current name`).
6. **A rename rewrites every link to the page**, whatever its case, to the new spelling. `[[rust]]`, `[[RUST]]` and `#Rust` all become the new name, each in its own form (`[[ ]]`, `#`, `#[[ ]]`). This includes a rename that only changes the case: one rule, no exception.
7. **Merge works by key.** Renaming *Rust* to *Go* when *GO* exists merges into *GO*, after you confirm, as today.

### In the database

8. **The `page` table gets a `name_key` column.** The rule "one page per name in a graph" becomes `UNIQUE (graph_id, name_key)`. `name` keeps the spelling. The key is computed in Rust (`name_key`), not in SQL: SQLite's `lower()` and `NOCASE` know only English letters.
9. **Every lookup by name uses the key:** opening a page, creating one from a link, rename, merge, import, and the integrity checks.
10. **The reference index does not change.** It stores page ids, not names. A block holding `[[Rust]]` and `[[rust]]` has one row for that page.
11. **The pages list is sorted by key**, so `apple`, `Banana`, `cherry` are in A→Z order whatever their case. The same index makes it fast.
12. **Search by page name uses the key too.** Today it folds only English letters (`lower()` in SQL); it then folds every script. Block text search is unchanged: FTS5 `trigram` already ignores case.
13. **The schema version becomes 2.** No releases have been made, so there is no upgrade: a database made before this change is refused when it opens, with the message `This database was made by an older log-vault. Create a new one and import again.` Nothing in it is changed.

### Import

14. **The importer uses `name_key`** where it lowercases names today. Its behaviour stays the same (the first spelling in the file wins), but the rule now has one owner.

### Integrity

15. **New rule:** every page's `name_key` equals `name_key(name)`. Debug builds check it after every write, like the other rules.

### Hierarchy

16. **Only hierarchy names count.** `a/b` is in a hierarchy; `a / b`, `a//b`, `/a` and `a/` are ordinary names, with `/` as a plain character. `lv-core` owns this rule, in one function `parent(name)` that gives the parent or nothing. It works on keys too, so *Projects/X* is a child of *projects*.
17. **Parents are not stored for being parents.** A link to `a/b/c` creates the page `a/b/c` only. The parents `a` and `a/b` exist as pages only if they have text or a link, as for every page. The hierarchy is still shown: it comes from the names, not from stored parents.
18. **A page with children shows a *Hierarchy* box**, after its own blocks and before linked references. It lists every child as a tree, A→Z by key, one level deeper per `/`. A part that has no page of its own (the `b` of `a/b/c` when `a/b` is not stored) is still a row, and opens like any other.
    - The box is read-only. In NAV, `↑`/`↓` reach it like the other boxes. In it, `↑`/`↓` select a row and `Enter` opens it. A click on a row opens it.
    - Opening a parent that has no page shows an empty page with its *Hierarchy* box. Like any page, it is stored only if you write in it.
19. **A child page's title shows the way up:** `a / b / c`. A click on `a` or `b` opens that parent. In NAV, `u` opens the parent of the open page.
20. **How the children are found, fast and with no new table:** one range query on the `UNIQUE (graph_id, name_key)` index from decision 8: `name_key >= 'a/' AND name_key < 'a0'` (`0` is the character right after `/`). It reads only the names under `a/`, however many pages the graph has. A name it finds that is not a hierarchy name (`a/ b`) is dropped by `parent`, so the rule stays in one place. It is asked when a page opens, like linked references.
21. **The pages list stays flat.** Sorted by key, a parent's children already come right after it.
22. **Rename takes the children along.** Renaming *a* to *z* also renames every child page: *a/b* becomes *z/b*, *a/b/c* becomes *z/b/c*. Only the start of each name changes; the rest is kept as written.
    - **Every link to every renamed page is rewritten,** each in its own form, as for a single rename (decision 6).
    - **Which children:** the stored pages the range query of decision 20 finds and `parent` keeps. A part with no page (`b` in `a/b/c`) has nothing to rename; its children are renamed anyway.
    - **A rename that only changes case** changes the children too: *Rust* to *rust* turns *Rust/x* into *rust/x*.
    - **Renaming a child** works the same from where it is: renaming *a/b* to *c* renames *a/b/c* to *c/c*, and *a* keeps its other children.
    - **Merges:** if a new name is already taken (*z/b* exists), the confirm popup names the first one and how many more: `"z/b" and 2 more already exist. Merge? y/n`. `y` merges each pair as today; `n` renames nothing.
    - **Refused:** a new name that its children could not sit under. A child's new name must still have the new name as its `parent`. Renaming *a* to `x/` would give `x//b`, which is not in any hierarchy. The message is `Pages under it can't keep that name`, on the store's error. A page without children can still be renamed to `x/`.
    - **All in one transaction,** as today: you never see half a rename. Afterwards the message says how many pages were renamed when it is more than one: `Renamed 4 pages`.
23. **Import:** Logseq's namespace pages come in by their names, with `/`. The hierarchy shows again with no extra step. Parent pages that had no text in Logseq are not stored, as decision 17 says.
24. **Links and tags are unchanged:** `[[a/b]]` and `#a/b` link to the page *a/b*.

## Built differently
- **Decision 1, how the key is made.** Each character is lowercased by itself (`char::to_lowercase`), not the whole name at once (`str::to_lowercase`). The whole-name form treats a Greek `Σ` at the end of a word differently, so the key of `a/b` would not always be the key of `a`, a `/`, and the key of `b`. The hierarchy range in decision 20 needs that to hold. Cost: a Greek word ending in `ς` and the same word in capitals are two pages.
- **Decision 2, "first spelling written".** Within one block, first means first in the text, left to right.
- **Decision 18, the Hierarchy list** is not a box with a border like the others: it is a titled list between the page's box and the linked references. It has no cursor of its own; in NAV a `▶` marks the selected row.
- **Decision 22, a parent with no page of its own can be renamed** when it has pages under it: they move. Before, renaming a page that is not stored was refused.
- **Decision 22, the order of the renames.** A renamed page may have the new name of another renamed page (`a/b`, when `a` goes to `a/b`, or when `a/b` goes to `a`). The pages are renamed from the far end, so each name is free when its page arrives. The random-edit test found this.
- **Tests:** "a graph of 10,000 pages answers in the same time" is checked another way: a test reads SQLite's query plan and requires the name index with both bounds of the range.

## What does not change
- **Block text search:** FTS5 is not touched. It indexes block text, not page names, and `trigram` already ignores case.
- **Journals:** dates have no letters, so nothing changes for them.
- **Graph names** stay case-sensitive.

## Known edges (accepted)
- **`ß` and `SS`:** *Straße* and *STRASSE* are two pages. Full case folding would need a new crate; `to_lowercase` is in Rust's standard library.
- **Turkish dotted and dotless i:** `I` lowercases to `i`, not `ı`, whatever the language.
- **The same letter written two ways in Unicode** (`é` as one character or as `e` plus an accent) stays two names. This is about Unicode normalization, not case, and is not part of this change.

## Overrides
- Spec 0001, *Words* (Page): names are case-sensitive, `[[Rust]]` ≠ `[[rust]]`.
- Spec 0001, *Rename*: exact, case-sensitive matches only.
- Spec 0002, decision 7: "log-vault treats them as two". The import's behaviour stays; only the reason changes.

## Docs to update when built
- `docs/concepts.md`: the *Words* table (Page), *References*, *Rename and merge*, *The tables*, *Integrity*, the import table (Pages `Rust` and `rust`), *Search* (page names).
- `docs/concepts.md`: a new section *Hierarchy*: the rule, why parents are not stored, and the range query.
- `docs/manual.md`: *Rename and merge* (children are renamed too, the merge popup, the new refusal), the new message in *If something goes wrong*, a new *Hierarchy* section next to *Linked references*, `u` in *Moving around (NAV mode)*, and the click on a title part in *Mouse*.
- `docs/architecture.md`, *Where rules live*: a new row for "two names are the same page when their keys match", owned by `name_key`. Its other places: the store's lookups and schema, the importer's `Names`, the editor's name compares, integrity. A second row for "what a hierarchy name is and who its parent is", owned by `parent`, with the store's range query listed as `sql`.

## Tests
- `lv-core`: `name_key` folds `Rust`/`RUST`/`rust`, Greek and Cyrillic; leaves Devanagari as it is.
- Store: `[[Rust]]` then `[[rust]]` gives one page named *Rust*, one index row; rename *Rust* → *rust* rewrites links and does not merge; merge by key; a schema-1 database is refused.
- Flows: clicking `[[rust]]` opens *Rust*, and the title says *Rust*.
- `lv-core`: `parent` for `a/b/c`, `a`, `a / b`, `a//b`, `/a`, `a/`. A property test: for random names, the names the range finds and `parent` keeps are exactly the names whose chain of parents reaches the page.
- Store: the children of `a` are `a/b` and `a/b/c` but not `ab` or `a b/c`; *A/x* is a child of *a*; a graph of 10,000 pages answers in the same time as a graph of 10.
- Flows: a page with children shows the *Hierarchy* box and `Enter` on a row opens it; `u` on `a/b` opens `a`.
- Store: renaming *a* to *z* renames *a/b* and *a/b/c* and rewrites links to all three; *ab* and *a b/c* are not touched; a taken child name needs `merge`; renaming *a* to `x/` with children is refused; it is one transaction (a failure leaves every name as it was).
