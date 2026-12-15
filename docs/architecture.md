# Architecture

```
log-vault   the app: screens, keys, editor (ratatui)
lv-store    the encrypted database (SQLCipher): blocks, reference index, search index, integrity check
lv-core     pure logic: block text format, [[references]], block diff
lv-import   pure: turns another app's export (Logseq EDN) into pages and blocks
lv-edn      pure: reads and prints EDN, the format Logseq exports. No dependencies
```
`lv-store` knows nothing about imports' formats: `lv-import` hands the app plain pages, and the app hands them to `lv-store`.

## The app, in parts
| Part | Job |
|---|---|
| `app`, `editor` | All UI state. `update(event)` changes it and returns *effects*. No terminal, no I/O. |
| `outline` | The editing core: plain functions on a list of block rows (new block, join, indent, paste, word wrap). No state. |
| `history` | Undo and redo: for each step, the rows it changed, before and after. |
| `search` | The search screen's state, and how results become rows (which 3 rows of a block, where the matches are). No drawing, no database. |
| `suggest` | Finds the link being typed at the cursor, and writes the chosen name in that form. |
| `config`, `options` | Settings, the options screen, and writing one changed value back to `config.toml` (`toml_edit`, so comments stay). |
| `backend` | Runs effects against the database. One effect in, one reply out. |
| `ui` | Draws the state. Never changes it. |
| `main` | Terminal setup and the loop that connects the three. |

## Never frozen
Three threads, joined by channels:
- **main** handles events and draws
- **input** reads keys and mouse
- **worker** does all database work, one effect at a time, in order

Anything slow (unlocking, saving, renaming, importing) happens on the worker. While it runs, the status bar shows a spinner and what it is doing.

## Tested without a terminal
Because `update` is plain state-in, effects-out, the flow tests feed it key presses and run the effects inline against a real encrypted database.
