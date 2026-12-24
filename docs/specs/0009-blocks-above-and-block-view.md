# 0009 — The blocks above a linked reference, and the block view

Status: built.

## Goal
A block that is nested under other blocks links to a page:

```
- India has many [[National Park]]s
  - MP has a few of them too.
    - People can spot [[Tiger]] in those places.
```

- On the *Tiger* page, the linked reference shows the third block **with the two blocks above it**, so you see what it was written under.
- Any block can be opened **alone**, in a *block view*: the block and everything under it, with the blocks above it on top. This is Logseq's zoom.

## Words
| Word | Meaning |
|---|---|
| **Parent** | The block one level above a block. "MP has a few…" is the parent of the Tiger block. |
| **The blocks above it** | The parent, its parent, and so on to the top level: "India…" and "MP…". The word *ancestor* is not used. |
| **Children** | The blocks one level under a block. |
| **The blocks under it** | The children, their children, and so on. |
| **Block view** | The page area showing one block alone, with the blocks under it. |

*Parent* is also used for page names (*a* is the parent of *a/b*). Where both could be meant, the docs say "parent block" or "parent page".

## Decisions

### The blocks above a linked reference
1. **They are shown in the box of the linked reference,** under its title and over its rows, outermost first:
   ```
   ┌ 2026-12-24 ──────────────────────────────┐
   │ India has many [[National Park]]s        │ dim
   │   MP has a few of them too.              │ dim
   │     - People can spot [[Tiger]] in those │ editable
   └──────────────────────────────────────────┘
   ```
2. **Each takes one row.** It is dim, has no `- `, and is indented as on its page. Only its first line is shown. It is cut with `…` when the line is too long or the block has more lines.
3. **They can't be edited here.** The cursor never enters them: the arrows step over them. The linked block and the blocks under it are edited as before, and are drawn under the rows above, one level deeper for each.
4. **Two linked blocks of one page are two boxes,** as before. Each has its own rows above, so a block they share is drawn in both.
5. **A click on a link** in such a row opens that page, as a click on a link does everywhere.
6. **A click anywhere else** on such a row opens the block view of that block.
7. **A click on the title** of a linked reference opens the whole page it is on, with the cursor in the linked block.
8. A linked block at the top level of its page has nothing above it and looks as it did.

### The block view
9. **What it shows:** one box. Its title is the page the block is on. Then the blocks above the block, as in decisions 1 to 3. Then the block and the blocks under it, all editable.
   ```
   ┌ 2026-12-24 ──────────────────────────────┐
   │ India has many [[National Park]]s        │ dim
   │   - MP has a few of them too.            │ editable
   │     - People can spot [[Tiger]] in those │ editable
   │     - Kanha is the best known.           │ editable
   └──────────────────────────────────────────┘
   ```
   There is no *Hierarchy* list and there are no linked references.
10. **It is a linked reference shown alone.** It is drawn, edited and saved by the same code: a save rewrites that block and the blocks under it on its page, and nothing else.
11. **The open page is the page the block is on.** The lists mark it, and `r` and the journals and pages lists work from it.
12. **Ways in:**
    - a click on a row above a linked reference, or above the block of a block view (decision 6);
    - `Ctrl-B` in EDIT: the block with the cursor, in the page's own text or in a linked reference;
    - a click on a block's `- `.
13. **Ways out:**
    - `u` in NAV: one level out, the block view of the parent. From a top-level block: the whole page, with the cursor in that block;
    - a click on the title: the whole page, with the cursor in that block;
    - `Ctrl-O`: back to where the first block view was opened from. Going from one block view to another adds nothing to the way back. If you are on that page already (after `u`, or a click on the title), it goes to the page before it;
    - anything that opens a page.
14. **`Ctrl-B` is a fixed key,** like `Ctrl-O`. It can't be given to undo, redo or the task key.
15. **An empty block can't be opened:** `An empty block can't be opened`.
16. **Emptying the block** of a block view deletes it from its page when you leave, as for a linked reference. If the leaving then doesn't happen, the whole page opens instead, since there is nothing left to show.
17. **The cursor and undo steps of a block view are not kept** after leaving it. The page it edited drops its own remembered steps, as after any edit from elsewhere.

### How a block is found
18. **The editor holds no block ids.** It names a block by its place: row *n* above linked reference *k*, or block *n* of linked reference *k* or of the page's own text. The worker, which holds the ids of what is on screen, finds the block.
19. **The page is saved first,** so block *n* on screen is block *n* in the database. If the rows up to that block would not be stored one block each, nothing opens and the status bar says so.
20. **The store gives the blocks above** with every linked reference, read from the page's blocks it loads anyway: no new query, table or column.

## What does not change
- The tables and the schema number.
- How linked references are found, grouped and saved.
- A linked block at the top level of its page.

## Known edges
- **`Ctrl-O` after leaving a block view by a link** goes back to the whole page the block is on, not to the block view. The way back holds page names only.
- **`Ctrl-O` works in EDIT only,** as before. After `u`, press `Esc` first.
- **Rename (`r`) in a block view** renames the page the block is on, and lands on the whole page.
- **Deep nesting:** every row above indents the box one more level. Indentation stops growing where a block would have fewer than 10 columns, as on a page.
- **Two blocks with the same text:** going from a block view to the whole page puts the cursor in the first block with that text.

## Tests
- Store: the blocks above for a nested and for a top-level linked block; a block alone, counted from a page and from a block; no such block. The random-edit test checks every block alone against its parents as stored.
- Flows, `a_nested_block_shows_the_blocks_above_it`: the rows above are drawn dim, cut and indented; the cursor steps over them; a click on a link; a click elsewhere opens the block view; an edit there reaches the journal; `u` twice; `Ctrl-O`.
- Flows, `a_block_opens_alone`: `Ctrl-B` in a linked reference and on the open block; a click on the title; a click on `- `; emptying the block; an empty block; a leave that doesn't happen.
