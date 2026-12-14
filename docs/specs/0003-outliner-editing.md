# 0003 — Outliner editing

Status: built. See *Built: what changed from the plan* at the end.

## Goal
Editing works like Logseq: each block is its own row, typed into directly. No `- ` to type. Enter makes a new block, Shift+Enter adds a line inside the same block.

## Words
| Word | Meaning |
|---|---|
| **Block** | One row: its text (one or more lines) and its children. Same as today. |
| **Focused block** | The one block with the cursor. |
| **Line** | One line inside a block's text. Shift+Enter starts a new one. |
| **Session** | From unlocking the database until quitting. |

## Decisions
1. **Each block is a row.** Blocks are shown as a tree, indented by depth. The `- ` marker is drawn, never typed or stored.

2. **Keys inside the focused block:**
   | Key | Action |
   |---|---|
   | Enter | A new empty block below, with the cursor in it. The text is **not** split, wherever the cursor is. |
   | Shift+Enter | New line inside this block. |
   | `- ` typed at the start of a line | That line becomes a new block (see 4). `-eggs` is plain text: the space makes the marker. |
   | Up / Down | Move between lines of the block; at the first or last line, move to the block above or below. |
   | Tab / Shift+Tab | Indent / outdent the block, with its children. |
   | Backspace at the start of a block | Join it into the block above. |
   | Ctrl-Z / Ctrl-R | Undo / redo. Both keys can be changed (see 6 and 6a). |
   | Esc | NAV mode, as today. |

3. **Where Enter puts the new block.** Always on the row right below. If the block has children, that row is its first child; otherwise it is its next sibling. (This is also what Logseq does. A sibling placed "right below" a block with children would steal those children.)

4. **No `- ` line inside a block.** Stored content never has a line starting with `- `.
   - Typing `- ` at the start of a line: that line, and the lines after it, leave this block and become a new block below.
   - **Paste:** all pasted lines go into the focused block as lines, at the cursor. Only a pasted line that starts with `- ` starts a new block, with its indentation as depth (the existing `parse` rule).
   - Imports already follow this (spec 0002, step 9).

5. **Our own small editing core, instead of `tui-textarea`.** ⚠ This corrects what was said before writing this spec. Checked in `tui-textarea` 0.7 source:
   - it has **no line wrapping** (decision 8 needs it), and
   - its undo is inside one text area, so it can't undo across blocks (decision 6).

   So for a block's text we need our own: text, cursor, selection, insert/delete, movement by wrapped line, copy/cut/paste. This is the largest part of the work. `tui-textarea` then leaves the project (the password fields already don't use it).

6. **Undo and redo cover the whole page,** not one block: typing, new block, join, indent, outdent, paste, delete.
   - Kept as a list of **steps**. One step stores what it changed: the blocks before and after (id, depth, text) and the cursor before and after. Undo puts back "before", redo puts back "after". Because a step stores real states, not a recipe to replay, undo can't drift from what was on screen.
   - **Grouping, the usual editor rule:** a run of typing is one step. A new step starts after a pause, a cursor move, a different kind of edit (typing → deleting), or any structure change (Enter, Tab, join, paste).
   - Any new edit clears the redo list.
   - No text diff is needed (histogram or other): diffs are for finding a change you didn't see. Here every change goes through our own keys, so each step is known exactly.
   - **Each page has its own undo list, kept for the whole session.** It is not cleared when you open another page: come back an hour later and undo still takes back your last edit there. Undo always acts on the page you are looking at, never on something off screen.
   - **When a page was changed from elsewhere** (a rename rewrote its references, a merge, or one of its blocks was edited through a linked reference on another page), its older steps may no longer fit. Rule: a step is applied only if its blocks are still exactly as that step left them. If not, that page's undo list is dropped and the status bar says `Nothing to undo: this page was changed from another page`. Text is never guessed at.
   - An edit made through a linked reference belongs to the undo list of the page you were on when you made it.
   - **Limit:** the newest 1,000 steps per page. Older ones are forgotten.
   - A block deleted and brought back by undo after a save gets a **new id** (ids are never reused). References to it are by page name, so they still work; this only matters for future `((block refs))`.

6a. **Undo is Ctrl-Z, redo is Ctrl-R. Both can be changed.**
   - **Why not Cmd+Z:** a terminal app only gets a Cmd key if the terminal passes it on, and most don't. iTerm2 keeps Cmd+Z for itself, macOS Terminal never passes Cmd keys, and Windows has no Cmd key. Ctrl-Z and Ctrl-R reach the app in every terminal we know of: Alacritty, iTerm2, Terminal.app, Windows Terminal with PowerShell.
   - Ctrl-Z does not suspend the app: while the app runs, the terminal is in raw mode and hands the key to us.
   - Why not Ctrl-Shift-Z for redo: most terminals send the same thing for Ctrl-Z and Ctrl-Shift-Z, so the app couldn't tell undo from redo.
   - Ctrl-U (today's undo) is dropped, so there is one key per action.
   - **Changing them:** in `config.toml`, or on the options screen (8a).
     ```toml
     [keys]
     undo = "ctrl-z"
     redo = "ctrl-r"
     ```
     A key must be Ctrl or Alt plus a letter, and not one the app already uses (Ctrl-Q, Ctrl-F, Ctrl-O, Ctrl-], Ctrl-C, Ctrl-X, Ctrl-Y). A bad value: the default is used and the usual one-line config warning is shown.
   - **If you want Cmd+Z anyway:** tell your terminal to send Ctrl-Z when Cmd+Z is pressed (iTerm2: *Settings → Keys → Key Bindings*; Alacritty: a `[[keyboard.bindings]]` entry). The manual will show both. The app needs nothing special for this.
   - Not done here: asking terminals for extended key reports (the "kitty keyboard protocol"), which would let some terminals send Cmd keys. It changes how every key arrives, so it would need all existing keys re-tested in every terminal, for a shortcut that still wouldn't work in iTerm2 by default.

7. **Session memory is kept in memory, not in a database table.** This covers the undo steps (6), the cursor position per page (9) and which journals were visited (10). Reasons:
   - All three reset with every session anyway, so a table would save nothing that memory doesn't.
   - A table would mean a database write on every cursor move and every keystroke.
   - Undo steps hold deleted text. In memory it is gone at quit; in a table it would sit in the database file after you deleted it.

   (You offered a table as an option. If there is a reason to want it, e.g. undo surviving a crash, say so and this changes; then it must not reset on start.)

8. **Wrapping is a setting,** in `config.toml`. No key toggles it.
   ```toml
   [wrap]
   blocks        = true    # long lines of blocks continue on the next row
   focused_block = true    # the same, for the block you are typing in
   titles        = false   # page and journal names in box titles and lists
   ```
   Not wrapped means: cut at the edge with `…`; the focused block scrolls sideways with the cursor. A wrapped block takes as many rows as it needs, and the page scrolls by row.

8a. **Options screen: `o` in NAV mode.** Every setting of `config.toml` can be changed without opening the file.
   ```
   ┌ Options ─────────────────────────────┐
   │   Wrap blocks              yes       │
   │ ▸ Wrap the focused block   yes       │
   │   Wrap titles              no        │
   │   Page width               66 %      │
   │   Accent colour            cyan      │
   │   Border colour            darkgray  │
   │   Error colour             red       │
   │   Undo key                 Ctrl-Z    │
   │   Redo key                 Ctrl-R    │
   └ ↑↓ select · ←→ change · Esc close ───┘
   ```
   - `↑` `↓` select, `←` `→` change the value (yes/no, ±1 %, next colour), `Esc` closes.
   - On a key row: `Enter`, then press the new key. A key that isn't allowed (6a) is refused with a reason.
   - A change shows on screen at once and is written to `config.toml` at once. No save step.
   - **Your file stays yours.** Only the value that changed is touched. Comments, blank lines, the order of settings and anything else you wrote by hand stay exactly as they were. This is done with the `toml_edit` crate (see 8b), not by writing the file again from scratch.
   - A setting that isn't in the file yet is added under its section. A missing file is created.
   - If the file has a mistake and can't be read as TOML, the app does not write to it: the change applies for this session and the status bar says the file needs fixing first.
   - Colours: `←` `→` steps through the named colours. A custom `"#rrggbb"` set in the file is shown but can't be edited on the screen.
   - If the file can't be written, the change still applies for this session and the status bar says why.
   - The file holds settings only, never journal text, so it stays a plain file outside the database.

8b. **New crate: `toml_edit`** (to report and confirm before installing). It reads a TOML file into a form that remembers every comment and space, lets one value be changed, and writes the rest back byte for byte. It comes from the same project as the `toml` crate we already use, and builds on the same parser crates already in `Cargo.lock` (`toml_parser`, `toml_datetime`, `toml_writer`, `winnow`, `indexmap`); the exact list is to be checked when it is added.
   - Why not our own "find the line and replace the value": TOML allows the same setting to be written several ways (`[wrap]` + `blocks = true`, or `wrap.blocks = true`, or `wrap = { blocks = true }`). A line replacer would handle the first and silently break the others.
   - Test: a file with comments, odd spacing and each of those three ways of writing; after changing one value, every other byte is the same.

9. **The cursor position is remembered per page,** for the session. Coming back to a page (or back from NAV) puts the cursor where it was.

10. **Empty blocks at the end of a page are dropped on save.** The first time a journal is opened in a session, the cursor starts in a new empty block at its end, ready to write. Later visits use the remembered position (9). Other pages open at their first block.

11. **Storage does not change.** Block rows, `content` with `\n` for lines, the reference index and the integrity rules stay as they are. Saving gets simpler: every edit knows its block id, so the text-matching step is no longer needed for the page's own blocks.

12. **Linked references** keep their behaviour: each box is one block tree in another page, edited with the same keys. Undo covers them too, as part of the page you are on.

## Settled
- Selection stays inside one block.
- Wrapping is set in the config, not by a key.
- Changing a setting in the app keeps the comments in `config.toml`.
- Custom `#rrggbb` colours are edited in the file only.
- Undo / redo are Ctrl-Z / Ctrl-R by default, and can be changed.

## Still open
Nothing. `toml_edit` was approved.

## Size
This replaces most of `editor.rs` and the page part of `ui.rs`, and adds the editing core (5) and undo (6). It should be built in steps, each with tests: editing core → block rows and keys → undo → wrapping → session memory → options screen.

## Not in this spec
Block references `((…))`, drag and drop, multi-block selection, undo that survives a restart.

## Docs to update when built
- `docs/manual.md`: the new keys table for EDIT, the `[wrap]` and `[keys]` settings, the options screen, how to map Cmd+Z in iTerm2 and Alacritty.
- `docs/concepts.md`: the blocks section (no typed `- `, the examples), saving and block identity, undo.
- `docs/architecture.md`: the editing core.

## Built: what changed from the plan
- **Extended key reports are asked for after all** (against 6a, "Not done here"). Without them `Shift+Enter` can't be told from `Enter`, and decision 1 needs that. Only the smallest level is asked for, and only where the terminal says it has it. `Alt+Enter` and `Ctrl-J` do the same job everywhere else. Cmd keys are still not used.
- **Saving still sends text** (decision 11 not done). The page's rows are turned into text and the database matches blocks as before. It works and kept the change smaller. Cost: a block moved or brought back by undo after a save gets a new id.
- **No "visited journals" record.** A journal with no remembered cursor opens in a new block at its end. Same result.
- **Wrapping has a fourth setting, `pages_list`,** for names in the pages list. Box titles and the pages list are cut with `…` when not wrapped. The journals list has only dates and never wraps.
- **An emptied linked reference is deleted when you leave the page**, not when you move off the box, so undo can bring it back.
- **Undo steps are dropped** when the page comes back different from how it was left (changed from another page). The first undo says so.
- **Terminal paste** arrives as one event (bracketed paste) and follows decision 4.
- **The whole page is laid out again on each key.** Measured, release build, 5,000 blocks: about 1.3 ms per key with drawing, 48 ms to save.
- **An undo step stores depth and text, not block ids** (6 said "id, depth, text"). The editor never sees ids; the database matches blocks on save.
- **More keys than the table in 2:** `Delete` at the end of a block joins the block below; `Ctrl-A` / `Ctrl-E`, `Ctrl-K`, `Shift` + arrows with `Ctrl-C` / `Ctrl-X` / `Ctrl-Y`, `Alt+Enter` and `Ctrl-J`.
- **More Ctrl letters are refused for undo / redo than 6a lists:** also `A`, `E`, `K`, `J` (used by the editor) and `I`, `M`, `H` (how terminals send Tab, Enter and Backspace).
- **Options screen:** ten rows, not nine (the pages list). `Enter` and `Space` also change a value.
- **Crates:** `toml_edit` added, `tui-textarea` removed.

### Not checked
- Real terminals. The tests run without one, so `Shift+Enter`, `Ctrl-Z` / `Ctrl-R` and paste still need trying in Alacritty, iTerm2 and PowerShell.
- Known gap: if leaving a page is refused after an emptied linked reference was deleted, typing in that empty box fails to save ("That no longer exists").
