# 0004 — Editor fixes and Cmd keys

Status: built.

## Goal
Spec 0003 gave the app its own block editor. This spec records what was added and fixed after that was built: Cmd keys for undo and redo, a check of what the terminal sends, and the bugs a code review found.

## Added

### Cmd keys for undo and redo
0003 (6a) said no to Cmd keys. That is changed.

- **`Cmd+Z` undoes and `Cmd+Shift+Z` redoes, always,** on top of the keys that are set. They are checked after the set keys, so they never get in their way.
- **A set key can be a Cmd key too:** `cmd-<letter>` or `cmd-shift-<letter>`, in `[keys]` of `config.toml` or on the options screen (`Enter` on the row, then press the key).
  ```toml
  [keys]
  undo = "cmd-z"
  redo = "cmd-shift-z"
  ```
- **Shift is allowed with Cmd only.** `Ctrl-Shift-Z` is still refused: most terminals send the same thing for it as for `Ctrl-Z`.
- **The defaults stay `Ctrl-Z` / `Ctrl-R`.** A Cmd key only reaches the app if the terminal passes it on, and many don't. With Cmd as the default, undo would not work at all there.
- **How Cmd reaches the app:** through the extended key reports the app already asks for at start (0003 turned them on for `Shift+Enter`). No new terminal setup in the app.

**Tried on a Mac:** neither Alacritty nor macOS Terminal passes `Cmd+Z` on. iTerm2, kitty, Ghostty and WezTerm are not tried. The support stays for terminals that do send Cmd keys. For the others the manual shows how to make the terminal send Ctrl-Z for `Cmd+Z`.

### `log-vault --keys`
Shows what the terminal sends for each key, one line per key press, and whether the terminal has the extended key reports. It opens no database. `q` quits. It answers "can this key reach the app at all?" for Cmd+Z, Shift+Enter, or any key in a terminal we haven't tried.

## Fixed
Found by a code review of 0003.

1. **Paste into the password, rename and new-graph fields had stopped working.** 0003 made pastes arrive as one event, and only the block editor handled it. Now the first pasted line goes into the field. In NAV mode a paste does nothing, so pasted letters can't act as keys. The pasted text is wiped from memory after use, since it may be a password.
2. **Typed text could be lost in an emptied linked reference.** The block is deleted by the save just before leaving the page. When the leaving then didn't happen (no page to step to, a rename refused, a failed save at quit), the empty box stayed, and typing into it failed with "That no longer exists". Now the box is taken off the page. The page's undo steps are dropped with it, because they name boxes by number.
3. **Undo steps were wrongly dropped** with "this page was changed from another page" on a page holding a line that is only `-`. Such a line is stored as an empty block, so the page came back looking different from how it was left. The check now compares the page the way it is stored.
4. **The options screen wrote into a config file the app refuses** (e.g. one with an unknown setting). The change was then lost at the next start without a word. Now such a file is not written, and the status bar says what is wrong with it.
5. **The cursor was drawn one column off** in a block scrolled sideways, when a wide character was cut by the left edge. Clicks were off the same way.
6. **A crash on terminals 3 rows high or less** when opening a page. Older than 0003.

Smaller:
- `Tab` / `Shift+Tab` that can't move the block no longer cause a save.
- Pressing redo first no longer hides the "nothing to undo" notice.
- `Ctrl-O` no longer does nothing once after a step past the end of the pages list.
- The terminal is given back if its setup fails at start.

## What this changes in 0003
0003 is left as it was written. Two things in it no longer hold:
- **6a, "Why not Cmd+Z" and "Not done here":** Cmd keys are supported now (*Added*, above).
- **Its "Known gap"** about an emptied linked reference is fixed (*Fixed*, 2).

## Known and left as is
- **A line that is only `-` inside a block** is saved as an empty block, and the `-` is gone when the page is opened again. This comes from the text format (a lone `-` is an empty block), which imports use too, so it is not changed here.
- **`PageUp` / `PageDown` in a wrapped pages list** move by as many names as the list has rows, which can be more than one screenful.

## Not checked
- Tests cover fixes 1 to 4 and 6. Fix 5 and the terminal setup fix have none.
- Cmd keys in a terminal that sends them: none was at hand.
- The terminal settings in the manual that send Ctrl-Z for `Cmd+Z` (iTerm2, Alacritty) are written from the terminals' docs, not tried.
- `Shift+Enter` in real terminals is still as in 0003: not tried.

## Docs updated
- `docs/manual.md`: Cmd keys, the table of terminals, `--keys`, the `[keys]` forms.
- `docs/concepts.md`: *Ctrl-Z and Cmd+Z*, paste into fields, the emptied linked reference that isn't left, config files with a mistake, the lone `-` line.
