# 0010 — Block references

Status: approved. Steps 1 to 3 are built, step 4 is not. What came out differently: section 17.

Contents: 1 Goal · 2 What is wrong today · 3 What you will see · 4 Block ids · 5 Database · 6 How data moves · 7 Code, crate by crate · 8 New crate · 9 Build order · 10 Tests · 11 Docs and rule map · 12 Known edges · 13 Not in this spec · 14 What this overrides · 15 Your answers · 16 Opening links · 17 Built differently

---

## 1. Goal
In Logseq a block can point at another block by its id:

```
- I will link a block reference here - ((6b15846e-7042-4fae-a3b3-ab01d6725f89))
```

- log-vault shows the text of that block in place of the id, and opens it on a click.
- References in a Logseq export still work after the import.
- You can write new ones, and see which blocks point at a block.

| Word | Meaning |
|---|---|
| **Block id** | A UUID that belongs to one block for as long as the block exists. |
| **Block reference** | `((block id))` inside a block. |
| **Target** | The block a block reference points at. |

---

## 2. What is wrong today

**Import** keeps the text `((…))` but throws away `:block/id` of every block. So every reference points at nothing.

**Saving** loses ids. The editor sends plain text, and the database guesses which new block is which old one (`match_blocks`):

```
Stored:              You add "!", press Enter and type "tea",
- buy milk           all before the save:
                     - buy milk!
                     - tea
```

One block became two, so no pair is found, and "buy milk!" is stored as a **new** block with a new id. Today nobody notices. With block references, every reference to "buy milk" would break.

So ids must become exact first. Everything else builds on that.

---

## 3. What you will see

### Reading a reference
1. **What counts:** `((`, a UUID of 36 characters (8-4-4-4-12, upper or lower case), `))`. No spaces inside. Not inside inline or fenced code. Anything else in `(( ))` is plain text.
2. **Inside a page link it does not count:** `[[((…))]]` is a link to a page with that name, as it is today.

### Showing it
3. **In a block without the cursor,** the first line of the target is shown underlined in place of the `((…))`, in the same 40 columns (section 16).
4. **In the block being edited** you see `((6b15846e-…))` as it is written. A block is being edited only in EDIT mode, with the cursor in it. In NAV mode every reference shows its text. The same condition decides the dimming of `DONE`, the wrapping, the sideways scroll and the marked selection.
5. **Only one level is filled in.** A `((…))` inside the shown text stays as written. Two blocks that point at each other can't loop.
6. **In the dim rows above a linked reference** it is filled in too.
7. **Target missing** (deleted, or never in the export) **or empty:** the `((…))` is shown dim, as written. Your text is never changed.

### Opening it
8. **It opens like every link, through the box of section 16.** The target opens in a block view. `u` goes one level out and `Ctrl-O` goes back, as now.
9. **All 40 columns are one link.** A right click on `[[p2]]` inside it is a click on the reference, not on the page *p2*.
10. **Target missing:** the status bar says `That no longer exists` (the message the store has for this).

25. **`Ctrl-]` looks at the whole block with the cursor** and shows the box, also for one link.
26. **A plain task word is in the box** like any other link.
27. **The keys for open link, open block and back can be changed** too.

### Writing one
11. **`((` opens the suggestions box** with up to 6 blocks whose text has all the words you typed. With a word of 3 or more characters all blocks are searched. Without one, only hot blocks are (section 17, *Heat*), and a last row says `Type 3 letters to search all blocks`. Each row shows the first line of the block and, dim, its page.
12. **`Enter` or `Tab`** writes `((id))` in place of what you typed. `Esc` closes the box. With nothing to choose, `Enter` makes a new block as always.
13. The block you are typing in is never offered.
22. **`Ctrl-C` with nothing selected copies `((id))` of the block with the cursor,** and the status bar says so. `Ctrl-Y` pastes it. An empty block is refused. `Ctrl-X` with nothing selected does nothing.
23. **The copy stays in the app:** in its own clipboard, in memory, for this graph only. Dragging with the mouse selects nothing, so it can't reach the system clipboard that way either.
24. **The copy, cut and paste keys can be changed,** in the config file and on the options screen, like the undo key.

### Seeing who points here
14. **A block view lists the blocks that refer to its block,** under it, with the title *Linked references*. They look and work like the linked references of a page: grouped by page, dim rows above, editable. With none, nothing is shown.
15. **Not listed:** blocks inside the view and the blocks above it. They are on screen already.

### Deleting and undo
16. **A reference does not keep its target alive.** Deleting a target gives no warning.
17. **Undo brings a deleted block back with its old id,** so references to it work again.

---

## 4. Block ids

18. **Every block has one,** from the moment its row exists in the editor. Imported blocks keep Logseq's. New ones are random (UUID version 4).
19. **Each row in the editor carries it.** A save sends rows with ids, and the database matches by id. Nothing is guessed any more.

| You do | The id |
|---|---|
| Type, `Tab`, `Shift+Tab` | stays |
| `Enter`, a typed `- ` on a later line | the old block keeps its own, the new block gets a new one |
| Join two blocks | the upper one keeps its own, the lower one's is gone |
| Undo | every block has the id it had before |
| Paste | new ids. Pasted into an empty block, the first pasted block keeps the id of that empty block |
| Rename or merge pages | stays |

20. **Unique within a graph,** not in the whole database, so one export can be imported into two graphs.
21. **There are now two numbers for a block.** Each has one job:
    - `id` (an integer, exists today): used only inside the database, for `parent_id`, the indexes and the search table. SQLite's search table needs an integer.
    - `uuid` (new): what the editor, the export file and `((…))` use.

---

## 5. Database

### Tables
Only the lines marked `new` change. Schema number **3 → 4**. *Heat* (section 17) adds one column and makes it 5.

```sql
CREATE TABLE block (
    id        INTEGER PRIMARY KEY AUTOINCREMENT,
    uuid      BLOB NOT NULL,                       -- new: 16 bytes
    page_id   INTEGER NOT NULL REFERENCES page(id) DEFERRABLE INITIALLY DEFERRED,
    parent_id INTEGER REFERENCES block(id) DEFERRABLE INITIALLY DEFERRED,
    position  INTEGER NOT NULL,
    content   TEXT NOT NULL
);
CREATE INDEX block_uuid ON block(uuid);            -- new

CREATE TABLE block_link (                          -- new
    block_id INTEGER NOT NULL REFERENCES block(id) ON DELETE CASCADE,
    target   BLOB NOT NULL,                        -- the uuid as written in the text
    PRIMARY KEY (block_id, target)
) WITHOUT ROWID;
CREATE INDEX block_link_target ON block_link(target);  -- new
```

`graph`, `page`, `block_ref`, `meta` and the search index stay as they are. `block_ref` says which **pages** a block links to; `block_link` says which **blocks**.

### Why like this
- **`uuid` is 16 bytes, not text.** Text would take 36 bytes, in the table and again in each index.
- **`block_uuid` is not `UNIQUE`.** Two graphs may hold the same id (20), and `block` has no graph column. Adding one would store the same fact twice. Uniqueness within a graph is kept by the save (below) and checked by the integrity check.
- **`block_link.target` has no foreign key.** A target may be missing, and may come back by undo. Then the row is right again without any work.
- **References stay in the text.** `block_link` is only an index of it, like `block_ref`.

### Other ways looked at
Measured on a made-up database of 200,000 blocks with 20,000 references, in the temp folder. It was plain SQLite, not encrypted, so the real numbers will be somewhat higher; the comparison holds.

| Question | This design | Cost |
|---|---|---|
| Find a block by its id | index `block_uuid` | 7 µs |
| Who points at a block | table `block_link` | 6 µs. The table added 0.2 MB to an 85 MB file, and no measurable time to writing |

| Other way | Result | Why not |
|---|---|---|
| **No `block_link`:** ask the search index for the text `((id))` | 618 µs, the same answers | 100 times slower. Still fast enough to open one block view, and it would save the table and its check. But it also finds `((id))` inside code, so every hit must be read again; references would depend on how search is built; and a count beside each block (section 13) would take seconds on a long page. The table costs almost nothing, so it stays. |
| **Ids as text** instead of 16 bytes | the file grows from 85 to 95 MB | Nothing gained. |
| **The uuid as the only id** of a block | not possible | The search index needs an integer per block. Every `parent_id` and index row would also grow from about 3 bytes to 16. |
| **Store the target's row number** in `block_link` instead of its uuid | | A missing target could not be stored. After undo brings a target back, every block that points at it would have to be found and written again. |
| **The id as a line of text in the block** (`id:: …`, as Logseq's own files do) | much less code: the editor stays as it is | The line shows in every block that is referred to, and it can be edited, deleted, or pasted twice. Writing a reference would have to add that line to a block on another page. And saving would still guess which block is which. |

### An example: your file after import

```
page        id  name                block  id  uuid        page  content
            1   2026-12-06                 3   6b15846e…   1     [[p2]] page 2
            2   2026-12-25                 5   6b2dee91…   2     I will link … ((6b15846e…))

block_link  block_id  target
            5         6b15846e…
```

### Old databases
Refused on opening, with the message there is today (`This database was made by an older log-vault. Create a new one and import again.`). No upgrade code. Both new parts come in step 1, so you make a fresh database **once**, not once per step.

### New integrity rules
Checked in debug builds after every write, and by the random tests:
- No two blocks of a graph have the same `uuid`.
- `block_link` equals what re-reading every block's text gives.

---

## 6. How data moves

### Opening a page
1. The worker loads the page as now. Blocks now come with their uuid.
2. It collects every `((…))` on screen: in the page's blocks, in the linked references and in the rows above them.
3. One indexed lookup per id gives the targets' text. The reply carries a list *id → first line*, named `targets`.

### Saving
1. The editor sends rows: *id, depth, text*. Until now it sent one text.
2. The store loads the page's stored blocks and looks up each row's id among them:
   - **found:** the same block. It is written only if its text, parent or position changed;
   - **not found:** a new block, stored with that id;
   - **used by another block of the graph, or twice in one save:** it gets a new id. This should never happen; it keeps rule 20 true if there is a bug.
3. Stored blocks that no row names are deleted.
4. `block_ref` and `block_link` are updated for the blocks whose text changed.
5. The reply carries fresh `targets`: the worker remembers which ids are on screen and looks them up again. So an edited target shows its new text after the save.

All in one transaction, as now. A box of a linked reference works the same, within its own blocks.

### One row can still become two blocks
A line starting with `- ` can't exist inside a block (*`- ` still means "a block"* in `concepts.md`). Today that rule is applied by turning rows into text and reading the text again. A new function in `lv-core`, `stored_form`, does the same for blocks with ids: the first part keeps the id, the rest have none and the store gives them one. The import uses it too.

### Import
1. `:block/id #uuid "…"` is read into the block.
2. If an id is there twice, the first block keeps it. A missing or broken id is treated as none. The store then gives a new one.
3. An empty block that the import drops takes its id with it.
4. The text of `((…))` is not touched, as now.

---

## 7. Code, crate by crate

### `lv-core` (still pure: it never makes a random id)
| | |
|---|---|
| `Block` | gets `id: Option<Uuid>`. `None`: no id yet, the store gives one. `parse` always gives `None`. |
| `stored_form` | new, see above. A test compares it with `parse(render(…))`. |
| `block_refs`, `BlockRef` | new: the references in a text, each with its place and id. Found by the same scan as page links (`scan_line`), so the rules about code are not written twice. |
| `block_ref_text` | new: writes `((id))`. |
| `typed_link`, `LinkForm` | a new form: a `((` being typed. |
| `diff.rs` | **deleted** (`match_blocks`, `lcs`), 123 lines with its tests. |

### `lv-store`
| | |
|---|---|
| `new_block_id` | new. The only place that makes a random id. The editor calls it. |
| `save_page`, `save_subtree` | same names and arguments; they match by id. |
| `index_block` | also keeps `block_link`. |
| `load_block` | takes a uuid. Also gives the blocks that refer to it. `Start` (page name plus a count) is deleted. |
| `linked_refs` | its grouping and sorting are shared with the list for a block. |
| `block_texts` | new: the texts of a list of ids. |
| `StoredBlock`, `LinkedRef.above`, `TextHit` | carry the uuid. |

### `lv-import`
`page_blocks` reads the id. `read` drops the second use of one id.

### `log-vault`
| | |
|---|---|
| `outline` | `Row` gets `id: Uuid`. New rows get one from `new_block_id`. |
| `history` | no change in code: steps hold whole rows, so they hold ids. |
| `backend` | Effects and replies carry blocks instead of text. `Target` is deleted: a block view is asked for by uuid. |
| `shown` (new file) | Pure: takes a block's text and `targets`, gives the text to show, which parts are underlined or dim, and for a place in the shown text the place in the stored text. |
| `editor` | Wrapping and clicks use `shown` for blocks without the cursor. |
| `suggest` | Offers pages or blocks. |
| `ui` | Draws the underlined and dim parts, and the page name in a suggestion. |

**The hardest part is `shown`.** Until now the text on screen was always the stored text. Now a click on screen column 40 can be column 60 in the stored text. That is why it is a small file of its own with its own tests.

**A block without `((` in its text skips all of this.** It is drawn and clicked exactly as today, so a page with no references costs one quick text check per block.

### What gets simpler
Because a row knows its block:
- opening a block view no longer counts rows from the top of the page, and no longer needs its check that every row is stored as one block;
- going from a search result or a block view to its page puts the cursor in the **right** block. Today it is the first block with the same text.

### Places that assume a block view has one box
From step 4 it can have more. These must look at the first box only: `stayed`, `leave_deleted_block`, `open_row`, and `doc` (the *Linked references* title).

---

## 8. New crate: `uuid`

- **What for:** to read, compare, print and make ids.
- **Why not `std::random`:** it is marked "nightly-only experimental API". It doesn't exist in the stable Rust we build with (1.100.1).
- **Version:** 1.30.0, with the features `std` and `v4` only. License Apache-2.0 or MIT.
- **What it brings:** one more crate, `getrandom` 0.4, which asks the system for random numbers. `getrandom` uses `libc` and `cfg-if`, which we already have.
- **Side effect:** it needs Rust 1.89. Our `Cargo.toml` says 1.85, so I raise that to 1.89.
- **Where:** `lv-core` uses it without `v4` (reading and printing only), `lv-store` with `v4`.

---

## 9. Build order
After each step all checks pass and I stop, so you can review and commit.

| Step | What | What you notice |
|---|---|---|
| **1. Ids** | Sections 4 and 5, import of ids, saving by id | A fresh database and import are needed. The cursor lands in the right block (section 7). |
| **2. Show and open** | Decisions 1 to 10 | Imported references work. |
| **3. Write** | Decisions 11 to 13 | `((` offers blocks. |
| **4. Who points here** | Decisions 14 and 15 | A block view lists them. |

---

## 10. Tests

**Step 1**
- `lv-core`: `stored_form` gives the same blocks as `parse(render(…))` for random blocks, and the first part keeps the id. What counts as a reference: upper case, too short, inside code, inside `[[ ]]`, two side by side.
- `lv-store`: the "buy milk" example keeps its id. Undo of a delete that was already saved gives the old id. An id used twice gets a new one. One export in two graphs. The random-edit test also checks that every kept row keeps its id.
- `lv-import`: your file, `crates/lv-edn/tests/inter-block-links.edn`: ids are kept, and one id used twice.
- **Tests that must change:** the store tests save plain text and rely on the guessing. Their helper will send ids. What they check stays, except `keeps_identity_where_it_can`, which goes with `match_blocks`.

**Steps 2 to 4,** as flow tests with key presses on a real encrypted database:
- Import your file, go to *2026-12-25*, see "[[p2]] page 2" underlined, click it, land in its block view, `Ctrl-O` back.
- `shown`: wrapping, wide characters, two references in one line, a click before, in and after a reference.
- Delete a target: dim. Undo: filled in again. Edit a target: the new text shows.
- Write one with `((`: with a match, without a match, `Esc`.
- A block view lists who points at it; an edit there reaches the source page; blocks above and inside are not listed.

**Speed:** I measure opening and saving a page of 5,000 blocks, and an import, before and after step 1, and give you the numbers.

---

## 11. Docs and rule map
- `concepts.md`: new heading *Block references*. Rewritten: *Block identity*. Updated: *The words*, *Saving*, *Block view*, *The tables*, *Why ids are never reused*, *Integrity*, *Import*, *Opening a text result*, *Suggestions while typing a link*.
- `manual.md`: how to write and open one.
- `architecture.md`, new row: what a block reference is. Changed rows: stored form of text, ids on a save, reference index, linked references, block view, suggestions, schema, integrity, opening a search result, import, the app and the worker, layout.
- `MAX_COPIES` does not go up. The check of `block_link` is a new copy. `text_from_rows` stops being one, because `stored_form` does its job.

---

## 12. Known edges
- Graphs imported before this have lost Logseq's ids. They must be imported again.
- **A block can't be moved with its id.** Copying its text and pasting it elsewhere makes a new block; references still point at the old one. A key to move a block would fix that, and is not in this spec.
- A block found by a word that is not on its first line is offered with its first line, so you may not see why it was found.
- `{{embed ((id))}}` and `[label](((id)))` show the target's text inside the rest, which stays as written.
- Search looks at the text as written, so it doesn't find a block by the text of its target.
- If a row has a line starting with `- ` that you didn't type as such (you deleted the characters before it), the split-off block gets a new id at each save until the page is opened again.

## 13. Not in this spec
- Real embeds: the target with the blocks under it, inside another block.
- A number beside each block that says how often it is referred to.
- References to a page by its id: `((id of a page))` counts as a missing target.

## 14. What this overrides
- 0001, *Block identity*: identity is now exact, not best effort.
- 0002, *Not in this spec*: "Block references `((uuid))` stay as text."
- 0002, decision 2: "A file-graph import never uses uuids". It does now. The EDN reader itself doesn't change.
- 0009, decisions 18 and 19: "The editor holds no block ids", and finding a block by counting rows.
- 0009, *Known edges*: "Two blocks with the same text".
- 0001, *Mouse*, and later specs: a left click on a link places the cursor.

## 15. Your answers
- **Old databases:** "We will do fresh database, because we haven't released this yet."
- **Crate:** "if UUID is reliable package, then use it." `std::random` can't be used (section 8).
- **Design:** "Then I think the decided specs is best. The performance advantage it gives is necessary. But we need to be very sure, that the system works reliably. Because now the design is getting more complex than most people can understand." And: `architecture.md` gets "a dedicated section on how it works".
- **Copying a reference:** "the clipboard can not be used, because this is privacy focused tool. And people use block references within same graph only, so we can keep the copy isolated." The key: `Ctrl-C` with nothing selected. "Ctrl-C also prevents user from putting their data in shared clipboard."
- **No selecting with the mouse:** "was that intentional? if yes, then I like it." It was a side effect of taking the mouse for clicks. Now it is a decision.
- **Changing the keys:** "the option to customize short cuts must remain. but I see neither ctrl+c or ctrl+y customizable. so add it."
- **Opening:** "Clicking on block link should take people to that blocks. We also need keyboard shortcut too for the same. [...] where there are multiple link (not just block link - user should instently have a list modal that they can escape use arrow key or press enter to go there)". And a key to open the current block: that is `Ctrl-B`, which was there already.
- **The list after `((`:** "Remove the min 3 word condition, start by showing atleast few options." And: "heat is about, how many times its linked, how long ago it was edited. [...] heat will also be LIMITER in how much one needs to search. when heat is same, for example when fresh graph is imported, just don't search. (show the search list box, prompting use to type few more words) — heat map doesn't need to work from day 1".
- **When the id is shown:** "when I moved to another journal, I think it never detected that cursor moved away." And: "Idea is keep very delebrate conditions in editor behaviours, so it's not glitchy for users." Decision 4 first said "the block with the cursor", which is also true in NAV mode.

## 16. Opening links
One way to open every link, web links, and block references that don't move the text. Built after step 2.

### Your words
- "Normal left click only controls where the cursor falls, like any normal editor. Right click will take you to that link." And: "link can be any link, block ref, weblink or linked page."
- "Mere left click won't just throw them on to the spot, it will first ask, if he wants to be taken to that link."
- "Always ask, no matter what. Don't create too many flow branches."
- "ctrl+] should work for all the links on the line, not just block ref. If we are opening a modal to let user choose, I think it can accomodate all. (for edge case keep scroll support too)"
- "I think default behavour should be fit, whatever that fits in space of `((uuid))` [...] when a linked block is shorter than that, aling the text in center, when text is longer just show `...` ellipsis — this will prevent layout shifts." And: "they can see more content of the block. [...] I think max 3 lines can be shown."

### The flow
**Something asks for a link → the box opens → `Enter` goes there, `Esc` stays.** No exceptions: not for a single link, a page, or a web link.

| You do | Result |
|---|---|
| Right click on a link | the box, with that link chosen |
| `Ctrl-]`, anywhere in the block | the box, with the link under the cursor chosen, otherwise the first |
| Left click, on a link or not | places the cursor |
| Left click on a link, with the new setting on | the box, with that link chosen |

```
┌ Open link ───────────────────────────────────────────────┐
│   TODO                                              page │
│ ▸ Buy milk and bread from the shop near the            block │
│   station, before it closes at nine. Ask                 │
│   [[Alice]] whether she needs something…                 │
│   https://example.org/list                           web │
│ ↑↓ choose · Enter open · Esc close                       │
└──────────────────────────────────────────────────────────┘
```

- **All links of the block are in it,** in the order of the text, each target once: `[[x]]`, `#x`, `((id))`, web links, and a plain `TODO`. The special case for `TODO` is gone.
- **A linked block shows up to 3 rows of its text,** then `…`. A long web address also gets up to 3 rows, so you see where it goes.
- **It scrolls** when the links don't fit. The chosen one is always fully in view.
- **With the mouse:** a left click on a row opens it, a click outside closes the box, the wheel moves the choice.
- **It never does nothing silently:** `No link in this block`, `This page is already open`, `This block is already open`, `That no longer exists`.
- `Ctrl-O` goes back, as now.

#### The setting
On the options screen: **Left click asks to open**, off by default. In the file:
```toml
[mouse]
left_click_asks = false   # true: a left click on a link asks to open it
```

#### What a left click still opens
Things that are not text you edit: the lists, the parts of a title, the *Hierarchy* rows, a block's `- `, and the dim rows above a linked block (they open that block). A link inside a dim row opens with a right click.

### Web links
- **What counts:** `http://` or `https://`, up to the next space. A `.`, `,` or `)` at its end is not part of it, so `[label](https://x.org)` works. Not in code, and not inside `[[ ]]`.
- **On screen** it stays as you wrote it.
- **`Enter` opens it in your browser,** with `open` on a Mac and `xdg-open` on Linux. No new crate.
- **Privacy:** the address leaves log-vault, and the browser may keep it in its history. Only that address leaves, and only after `Enter`. `concepts.md` will list it as the one way out you choose yourself.

### Block references keep their size
**A reference always takes the 40 columns of `((id))`.**

```
- Buy ((6b15846e-7042-4fae-a3b3-ab01d6725f89)) today       writing
- Buy              [[p2]] page 2               today       reading, short: centred
- Buy [[Alice]] asked for milk, bread and som… today       reading, long: cut with …
      ‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾
```

- All 40 columns are underlined, so you see where the link is and where you can click.
- Rows no longer move when you start or stop writing. (They still can if your two wrap settings differ.)
- Where the page is too narrow, it breaks at the same places as `((id))`.
- Target missing: `((id))`, dim, as now.
- This is the only way of showing it. I'm not adding a "full text" setting: it would bring back the moving rows, and the box shows more.

## 17. Built differently

### Step 1
- **More checks than planned,** for the reliability you asked for:
  - A test types, joins, pastes and undoes at random in the real app. After each save it compares every block and its id on screen with the encrypted database. At the end it undoes everything, which must give back the exact start, ids included.
  - I broke the code on purpose in 8 ways (undo with new ids, a join that keeps the wrong id, a missing index row, …). The tests noticed all 8.
- **An old mistake fixed:** a line that was a dash followed by a tab was stored as `-` and became a block of its own only at the *next* save. Now it is one from the start.
- **The dedicated section** is *Block references* in `architecture.md`. Each step updates it.
- **`MAX_COPIES`** stays 48. `blocks_from_rows` (the old `text_from_rows`) is still listed as a copy, because it leaves out empty blocks at the end. The check of `block_link` is in the row of the reference index, whose check was listed already.
- **Two small changes in old code** (`lv-edn`, `backend.rs`), only because clippy has more hints for Rust 1.89.

Speed, release build, a made-up encrypted database of 55,000 blocks:

| | Before | After |
|---|---|---|
| Import, 55,000 blocks | 5.0 s | 5.0 s |
| Open a page of 5,000 blocks | 3.4 ms | 3.4 ms |
| Save it, one block changed | 3.8 ms | 4.0 ms |
| Save it, 200 blocks changed and 1 new | 849 ms | 70 ms |

The last row was slow because the guessing gave up on so large a page: thousands of unchanged blocks were deleted and stored again, with new ids.

### The copy key
Decisions 22 to 24 were built after step 1, before step 2.

### Step 2
- **The new file is `links.rs`,** not `shown.rs`: it also holds what a link opens and which links a block offers.
- **`Ctrl-]` can be set as a key,** so a key may be `]` as well as a letter.
- **Two links side by side** (`[[a]][[b]]`): a click on the first character of the second one opened the first one. Fixed.

Speed, release build, a page of 5,000 blocks:

| | Before | After | After, 1,000 of them with a reference |
|---|---|---|---|
| Open the page | 2.8 ms | 3.1 ms | 9.2 ms |
| Press a key | 0.35 ms | 0.43 ms | 0.61 ms |
| Draw the screen | 0.50 ms | 0.57 ms | 0.72 ms |

### Opening links
Speed, release build, a page of 5,000 blocks, 1,000 of them with a reference:

| | Before | After |
|---|---|---|
| Open the page | 9.2 ms | 9.3 ms |
| Press a key | 0.61 ms | 0.37 ms |
| Draw the screen | 0.72 ms | 0.49 ms |

### Step 3
- **All blocks are searched from one word of 3 characters on,** not 3 characters in all: that is what the search index can look up. Shorter words beside it narrow the result.
- **The chosen block shows its text at once,** before the save.
- **In a `[[` that is not closed, `((` is part of the page name,** as it is once the link is closed. A `[[` inside a `((` offers pages first.
- **Search was slow, and is fixed.** SQLite read every block of the graph and asked the search index about each one. That was so for `f` as well; with `((` it would run at every key. The query now fixes the order.

One lookup, release build, a made-up encrypted database of 55,000 blocks:

| | Before | After |
|---|---|---|
| A word in one block | 18.6 s | 0.8 ms |
| A word in thousands of blocks | not measured | 22 to 36 ms |

### Heat
Built after step 3. **Heat = links + freshness.** Links: how many blocks point at the block. Freshness: 3, 2 or 1 if its text was edited within 1, 7 or 30 days.

- Without a word of 3 characters, only the 500 most linked blocks and the 500 edited last are looked at. A block without heat is not offered.
- An import, a page rename and moving a block are not edits.
- The search on `f` doesn't change.
- **Schema 4 → 5:** `block` gets the column `edited` (seconds, empty for an imported block), with an index. A fresh database is needed, as you decided.
- **Links are counted over all graphs.** Counting only those of the open graph took 38 ms instead of 7. It matters only if one export is in two graphs.

Speed, release build, a made-up encrypted database of 55,000 blocks with 10,000 references and 2,000 edited blocks:

| | Before | After |
|---|---|---|
| `((` | no list | 6.5 ms |
| `((m` | no list | 7.2 ms |
| Two characters that no block has | no list | 6.8 ms |
| Save a page, 20 blocks changed | 3.2 ms | 3.3 ms |
