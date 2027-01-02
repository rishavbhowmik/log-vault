# 0014 — A GUI, and what else is missing to replace Logseq

Status: in progress.

| Part | State |
|---|---|
| The Mac app, in Flutter (section 2) | Built: writing, files, search, and the same database as the terminal app. What it does: `docs/manual-gui.md` |
| Files (section 2) | Built: added by drag and drop, shown by name, listed, deleted. Images and PDFs are shown in the app, with small pictures in the blocks |
| What the Mac app still lacks (section 2) | All five steps are built. Tests for `gui/` and `lv-app` are not |
| Screenshots (section 2) | Built, for the Mac |
| Obsidian (3), export (4), auth app (8) | Proposals, not built |
| Backup (section 5) | Moved to spec 0015 |

Contents: 1 Your words · 2 The GUI · 3 Import from Obsidian · 4 Export · 5 Backup · 6 Other gaps · 7 Questions · 8 An auth app

---

## 1. Your words
On what this spec is for:
- "we can also create specs 0014 now that is features that don't make us replacement for logseq yet."
- "infact 0014 should talk about entire GUI because, then we can also support images. normal people can use it too."

On the GUI:
- "I think, it's final. I will build desktop & mobile apps in flutter only for now. Think about gpui based desktop app later (because this fullter app is taking 200MB in runtime, I wanted it to be better than logseq), not now."
- "Only show recent pages in right bar. rest of the window will be for editor. to got to other days, you don't need a list, you can just scroll down and go there."
- "the clipboard can not be used, because this is privacy focused tool"
- "for full page list, full file list, we have dedicated layouts. on app right bar only has task list & recent items (the recent pages & files)". Built.
- "see if we can get rid of the top notch of the app, the space next to red yellow green window buttons. we can fill that space to keep the app clean." Built: the app draws up to the top edge; back, the journal and search are in that row.
- "like in app's notes app, the window edges have bigger radius", "the search button is too small", "the partition line of right bar is stupid", "you gave option just go back, but there should be both", "the \"today button\" should be something that hovers over the older journal's top center, with up arrow key. \"Today's journal\"". Built: the corners are those macOS gives a window with a toolbar.
- "I think both TUI & GUI can share common DB." Built: one file, and a lock so that only one app has it open.
- "editor features should match that of TUI in the GUI. because TUI's editor controls are perfect." Built: every key of the terminal app's EDIT mode, one undo for a page and its boxes, block view.

On files:
- "Ability to add file. Just drag & drop image, pdf, csv, ppt... etc. (No need to show preview right now, just file name is enough). But that means, we need new tables in the DB, I need to review the structure."
- From spec 0015: "Media files will be segmented, even when storing them in sqlite. each segment will be treated like a block."

On import and export:
- "we haven't tested import from obsedian. (it doesn't have date journal system, but we still have nested page system, and pages can store their own data & our full text search is free)"
- "another feature is how do we export?"

---

## 2. The GUI

### Why
- **Normal people.** A terminal app with EDIT and NAV modes is for people who live in a terminal. Everyone else needs a window, a mouse that selects text, and menus.
- **Images and other files.** A terminal can't show them in a way that works everywhere.
- **Phones.**
- The terminal app stays. Both use the same kind of database file.

### Decided: Flutter
**Flutter, for desktop and mobile, over our Rust core (2026-12-29). The Mac comes first.** Dart does the input, the drawing and the editor's own state. Rust does the storage, the search and the text rules, called through `flutter_rust_bridge` 2.13.0.

#### How we got there
| Choice | What spoke for it | Why not, or not now |
|---|---|---|
| A web view around the Rust core (Tauri) | The best text editing there is, for free | A second language and a large tool chain. The web view must be locked down so it loads nothing from outside |
| Another Rust GUI library (`egui`, `iced`) | One language, one small program | We would build the text editing ourselves; weaker input methods and screen readers |
| The Mac's own toolkit (SwiftUI) | The best result on a Mac | One system only |
| Native Shell (nsh.dev) | Desktop, phone and web from Rust | Young (version 0.11.1), and its docs don't say how stable it is. Only its docs were read |
| **`gpui`**, the library of the Zed editor | Rust only, drawn on the graphics card. This was the first plan | Desktop only, and the text editing is ours to build. **May come later for the desktop,** to use less memory |
| **Flutter** | Desktop and phone from one code, with text input solved on both | **Chosen.** Its price: Dart as a second language, a bridge, and more memory |

What settled it: a small trial. The bridge worked, SQLCipher runs inside the Mac app, and you found typing, indentation and scrolling good.

- **The open worry is memory:** about 200 MB while running (your number; not measured or looked into by me). You want to be better than Logseq there.
- **So that `gpui` stays possible,** what a second desktop app would need stays in Rust.
- **Not checked for phones:** building SQLCipher for iOS and Android, and how the day-by-day journal and the right-click menu should work by touch.

### What it must keep
| Rule of the project | In the GUI |
|---|---|
| One encrypted file; no plain journal text outside it | The same database and the same `lv-store`. Files go inside it too, cut into parts |
| The app never talks to the network | The same. No update check, no fonts or scripts loaded from outside, no statistics |
| The same rules as the terminal app | Shared Rust code (*Shared code*, below) |
| No custom crypto | Nothing new: SQLCipher as today |
| No `unsafe` | Only in the file the bridge generates, as you approved |
| Journal text never reaches the system clipboard | Built so: the app has its own clipboard. It reads the system's when you paste, and when you copy, to know which copy is newer |

### Shared code
Spec 0013, section 8, decided which jobs are shared. What is true today:

- **Shared:** the database, the text rules, search, suggestions, and the changes to the tree of blocks: a new block below, join, indent, outdent, paste.
- **How the tree changes are called:** Dart gives Rust the page's blocks and gets them back changed. It costs about 0.2 ms on a page of 200 blocks, 0.9 ms on 1,000 and 4 ms on 5,000 (measured on your Mac, blocks of about 140 characters).
- **Still decided in Dart:** deleting a block with those under it, which only the Mac app has.
- **Written twice in Rust:** how page names and journals are merged in search and suggestions (`backend.rs` and the bridge).
- **The crate `lv-app` of spec 0013** is where these belong. Until it exists, the bridge uses the terminal app's crate, which brings `ratatui` into the build.

### What the Mac app still lacks
Compared with the terminal app, in the order I'd build it. The order is a proposal.

| Step | What |
|---|---|
| 1. Safety | Built: the lock, typing a new password twice, a message when saving a linked box fails, and a question when saving fails while quitting |
| 2. Writing | Built |
| 3. Finding | Built: the tasks, a list of all pages, back to the previous page |
| 4. Pages | Built: rename and merge, hierarchy, web links |
| 5. The rest | Built: graphs, Logseq import, options (task tracking, a click asks to open, the colour), block view. The keys can't be changed |

Also missing: automated tests for `gui/`. The trial was tested by hand and by tests that were thrown away.

### Files: images, PDF, CSV, PowerPoint and any other
**Built,** first the files and their names, then the viewers. Your words for those: "we will work on file viewers, to view the files inside the app itself — images & pdfs will be enough for now".

#### The tables
Three new tables. No existing table changes.

```sql
CREATE TABLE file (
    id       INTEGER PRIMARY KEY AUTOINCREMENT,
    uuid     BLOB NOT NULL,                      -- 16 bytes; what a block's text points at
    graph_id INTEGER NOT NULL REFERENCES graph(id),
    name     TEXT NOT NULL,                      -- 'report.pdf', as it was dropped
    size     INTEGER NOT NULL,                   -- in bytes; -1 while the file is being added
    added    INTEGER NOT NULL,                   -- in seconds, like block.edited
    md5      BLOB,                               -- of the contents; NULL while the file is being added
    thumbnail BLOB                               -- NULL: none made yet; empty: none can be made
);
CREATE INDEX file_uuid ON file(uuid);

CREATE TABLE file_part (
    id       INTEGER PRIMARY KEY AUTOINCREMENT,
    file_id  INTEGER NOT NULL REFERENCES file(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,                   -- 0, 1, 2…
    data     BLOB NOT NULL,                      -- the contents: 256 KB; the last one is shorter
    UNIQUE (file_id, position)
);

CREATE TABLE block_file (                        -- the reference index: links to files
    block_id  INTEGER NOT NULL REFERENCES block(id) ON DELETE CASCADE,
    file_uuid BLOB NOT NULL,                     -- 16 bytes: file.uuid, as written in the text
    PRIMARY KEY (block_id, file_uuid)
) WITHOUT ROWID;
CREATE INDEX block_file_uuid ON block_file(file_uuid);
```

| Choice | Why |
|---|---|
| The bytes are in their own table | Listing names never reads the bytes |
| Parts of 256 KB | Your segments. A file never has to be in memory as a whole, and one value can't reach SQLite's limit of about 1 GB |
| `thumbnail` is the last column | Reading the others never reads it |
| `block_file` holds the uuid, not a row number | Same as `block_link`: undo can bring a reference back, and it is right again |
| A file belongs to one graph | Same as pages: nothing crosses graphs |
| No type column | The end of the name says it (`.pdf`) |
| `md5` | Your words: "keep md5 hash to check if files are identical. as user if they want to create duplicate file or use existing one." Compared together with the size, so a new file is only read twice if a stored one is as long |

#### How a block points at a file
`((file:6b15846e-7042-4fae-a3b3-ab01d6725f89))` in the block's text. On screen it is the file's name. It works like a block reference: for the cursor it is one character, and `Backspace` deletes all of it.

- **The name is only in `file`.** Written in the text it would be a second copy, and names break links: `Invoice #12.pdf` would make a tag `#12.pdf`.
- **Search** therefore looks at file names too, and shows the blocks that hold them, first. Text search alone would not find `report`. The word `file` finds every block with a file, because the index holds the text as written. In the Mac app the files themselves are results too, between the pages and the text, so one that no block points at is also found.
- A block can hold text and several files.

#### Finding a file while you write
Your words: "when someone types `((file:` it should work in sample principle as block search. it should search & show files. initial the heat map ones, then search by file name. the results should also show dates when the file was added." Built, in both apps. Differences from blocks: one letter is enough to search all files, and files without heat are offered too, last.

#### Adding a file
- Drop on a block: the reference goes to the end of its text. Drop beside the blocks: a new block at the end. Several files: one block each; the first goes to the end of the block they were dropped on, the others into new blocks below it.
- A folder is refused with a message.
- **The parts are written first, about 8 MB in one transaction, and the reference last.** So typing and saving go on in between, and a crash leaves at most a half file, with the size -1. The next start removes that.
- The original on your disk is not touched. It stays there unencrypted until you delete it.

#### When a file goes
Your words: "The files will stay for ever. People will have a place to view all files in a place, they can delete those files from there."

- **The list of files** in both apps (`l` in the terminal app, asked for later: "the TUI has no way to show the file present in the DB"): name, size, day, and how many blocks point at each. The bin (`d` in the terminal app) deletes one, after a question. Blocks that point at it stay, and show `((file:id))` dim.

- **The space is given back,** so the database gets smaller. SQLite doesn't do this by itself: `auto_vacuum = INCREMENTAL` has to be set when a database is made.

#### Databases you already have
The schema number goes from 5 to 7 (6 was the same without `md5`, for a day; 8 came with `[text]((…))`, spec 0015, section 14; 9 with `thumbnail`). **There is no upgrade: you create a fresh database.** Your words: "We still haven't released anything, so we can still create fresh DB." An older database is then refused, as today. `auto_vacuum` is set when the new one is made.

#### Files in a Logseq import
Built. Your words: "for us files are different entity. which means our import feature also has to improve", and "for files `[]((file:<uuid>))`". `![i2.jpg](../assets/i2_1798530634613_0.jpg)` becomes `[i2.jpg]((file:id))`, and the file comes in as `i2.jpg`. The export has only the path, so the app looks in the folder `assets` beside the `.edn` file.

#### Thumbnails
Your words: "keep a thumbnail blob column in file table", "later thumnails can be created in background on demand", "it won't block UI or any other background process", "if needed maintain a table for task queues", "it will prioritise based on their freshness".

- **No table for jobs: it is not needed for this.** What is still to do is already in `file`: a thumbnail that is NULL. One that failed is stored empty, so it isn't tried again and again. A second table would have to be kept in step with that.
- **The order lives in memory.** When a journal or search results are shown, their files go to the front, the newest demand first. A demand is only worth something while the app is open; after a restart, what is on screen asks again.
- **Built with the viewers:** one worker of its own, one file at a time, each stored in its own short transaction, so saving never waits for it.
- **When one is made:** a block with the file, its row in the list of files, a text result of search, or a row offered after `((file:` comes on screen. All of them use the same picture of 800 pixels: a smaller one would need another column and save almost nothing.
- **800 pixels** on the longer side, as JPEG, or PNG if parts can be seen through.
- A table is worth it for a job whose need can't be read from the data. None is planned.

#### Integrity: new rules
- `block_file` equals what re-reading every block's text gives.
- The parts of every file in the list are numbered without a gap, and their sizes add up to `size`.
- No two files of a graph have the same uuid.

#### Measured
200 MB of random bytes, encrypted, on your Mac, one run each, with a scratch database:

| Part | Write | Read | Size on disk |
|---|---|---|---|
| 64 KB | 0.66 s | 0.31 s | 206.6 MB |
| **256 KB** | 0.63 s | 0.29 s | 205.0 MB |
| 1 MB | 0.62 s | 0.28 s | 204.6 MB |
| 4 MB | 0.62 s | 0.28 s | 204.5 MB |

Speed doesn't decide it. 256 KB is small enough for the sync folder of spec 0015 (it answers question 4 there). One step of 8 MB took at most 30 ms. Deleting took 1.1 s, giving the space back 0.4 s.

#### Viewers
- **The system draws them:** PDFKit and ImageIO, in about 150 lines of Swift (`Pictures.swift`). No package was added. Another system needs its own such file.
- **A PDF is shown as pictures of its pages,** not with Apple's own view: that one can copy text to the system clipboard.

#### Crates and packages
None planned. Flutter has no drag and drop from Finder; about 30 lines of Swift in our window class should do it, in place of a package. Built that way. One crate was added later: `md5`, for the hash.

#### Also to know
- **In the terminal app** a block shows the file's name too. Adding files there is not in this step.
- **The database grows by the size of the files,** and an outsider can see how much.
- **Not built:** getting a file out again, pasting an image, sync.

### Screenshots
Your words: "in mac when you do cmd+shift+4 it takes screen shot of area you want and stores it on disk. our screenshot feature stores it directly into log-vault db."

Built, for the Mac. What follows the next heading in bold was the proposal.

**Your answers:** "Ctrl+Shift+4 for selecting the an area of screen to screenshot / Ctrl+Shift+3 for full-screenshot of selected monitor / screenshot is always added to today's journal, with timestamp mentioned in the description."

**As built:**
- The shortcuts work in every program while the app is open and unlocked (Carbon `RegisterEventHotKey`, which needs no permission of its own).
- The pixels come from ScreenCaptureKit, in memory, so it needs macOS 14 and the *Screen Recording* permission. No crate and no package was added. `lv-store` got `add_contents`, which stores a file from memory through the code `add_file` uses.
- "Selected monitor" is the screen the pointer is on.
- The timestamp is the link's own text: `[Screenshot 2026-12-29 14:03:22]((file:id))`.
- Not built: one window alone, drawing on the picture, reading text from it, other systems.
- Not checked by a test: the permission, the dragging and a second screen. They need a person.

**The proposal:**

- **A shortcut in the desktop app:** drag an area, and the picture goes into the open block as a file. It is never a file on disk and never on the system clipboard.
- **It must be taken in memory.** The system's own `screencapture` tool writes a file, which breaks "no plaintext journal data outside the database". So the app asks the system for the pixels itself. On a Mac that needs the user's *Screen Recording* permission. Not checked: how to do this from Flutter, on each system. Any crate or package is named before it is added.
- **The system's own shortcut still writes to the Desktop.** We can't change that; the manual says to use ours.

---

## 3. Import from Obsidian
Not built. A proposal.

### What an Obsidian vault is
- A folder of Markdown files, in sub-folders. No export step: the vault itself is the input.
- A note is prose: headings, paragraphs, lists. It is not an outline of blocks.
- Links are `[[Note]]`, `[[Note|shown text]]`, `[[Note#Heading]]`, `[[Note#^id]]`. A link names the note, not its folder.
- Tags are `#tag` and `#a/b`.
- **One correction:** Obsidian does have journals, as a built-in plugin called Daily notes. It makes one file per day, named `YYYY-MM-DD.md` unless the user chose another format. So these can become our journals.

### What becomes what (proposal)

| In the vault | In log-vault | Open point |
|---|---|---|
| `folder/sub/Note.md` | The page `folder/sub/Note`, so the folders become the hierarchy | Question 4 |
| `[[Note]]`, which names a note in any folder | `[[folder/sub/Note]]`, written again so it still finds the page | |
| A file named by a date | A journal. The format is found as for Logseq: every file name votes | |
| A paragraph | A block | |
| A list item | A block, nested as in the list | |
| A heading | A block with the heading's text. What is under it becomes its children, by heading level | Question 5 |
| A code block | One block, kept whole | |
| The properties at the top (between `---` lines) | A first block holding those lines, as for Logseq page properties | |
| `- [ ] buy milk`, `- [x] buy milk` | `TODO buy milk`, `DONE buy milk` | |
| `#tag`, `#a/b` | The same. `#a/b` already means a page under `a` | |
| `[[Note\|shown text]]` | `[shown text]((Note))` | Needs spec 0015, section 14 |
| `[[Note#Heading]]` | `[[Note]]`; the heading part is dropped | |
| `^id` at the end of a paragraph, and `[[Note#^id]]` | A block reference `((id))` to that block | |
| `![[Note]]` (a note shown inside another) | A plain link `[[Note]]` | |
| Pictures and other files | Stored as files (section 2, *Files*), and linked from the block that showed them | |

### How it would be built
- **A new reader in `lv-import`,** beside the Logseq one. It returns the same pages and blocks, so `lv-store` and the app's import form don't change.
- **The command:** `log-vault --import <folder>`. A folder means a Markdown vault; a `.edn` file means Logseq, as today.
- **No new crate, as far as I can see.** The reader needs only lines, indentation, headings and links, which `lv-core` already reads. If Markdown turns out to need a real parser, I will name the crate and ask first.
- **The same reader would take a Logseq file graph** (its `journals/` and `pages/` folders) and our own export (section 4). That makes one test possible: export, import again, compare.
- **Tests:** a small made-up vault written by the test into the temp folder. Never a real vault.

---

## 4. Export
**Not now.** Your words: "we will not work on any kind of export system at the moment in 0014". What follows is only a proposal for later.

Not built. A proposal.

### Why
- Without a way out, nobody should trust the app with years of notes. An export is what makes "replacement for Logseq" honest.

### The conflict with our own rule
- The rule today: "No plaintext journal data outside the database."
- An export in Markdown breaks it on purpose. So it must be something only you start, never something the app does by itself, and it must say what it does.

### Proposal
- **`log-vault --export <folder>`.** It asks for the password, then writes every graph as Markdown.
- **The layout is Logseq's file graph:** `<folder>/<graph>/journals/2026_12_27.md` and `<folder>/<graph>/pages/<name>.md`. Logseq opens such a folder as it is. Obsidian opens it too.
- **The text is what we store already:** blocks as `- ` rows with their indentation.
- **Files** go to `<folder>/<graph>/assets/`, as in Logseq, and the block links to them there.
- **Block references keep working:** a block that some `((id))` points at gets Logseq's line `id:: <id>` under it. Other blocks get none.
- **Safety:**
  - The folder must be new or empty, and is made readable only by you.
  - Before it writes, it says: `This writes your journal as plain text, not encrypted, to <folder>.` and waits for `y`.
  - Only one other thing would write something unencrypted: *Save a copy…* for a single file (question 16).
- **Not in the app's screens.** A command line option can't be pressed by accident.
- **To check before building:** how Logseq writes a `/` and other special characters of a page name in a file name.

An **encrypted** export is not needed: that is the sync folder of spec 0015.

---

## 5. Backup
Moved to spec 0015, *Sync and recovery*. Files make it more pressing: the database can then grow to gigabytes, and copying all of it for a backup gets slow.

---

## 6. Other gaps
What Logseq has and neither of our apps does, for you to pick from. Not proposals.

| Gap | Note |
|---|---|
| Change the password | Not possible today. With the key file of spec 0015 it rewrites one small file |
| Move a block to another page with its id | Today cut and paste makes a new block; references to the old one point at nothing |
| Select several blocks; move a block up or down | Only text inside one block can be selected |
| Fold a block's children | Long outlines can't be collapsed |
| Text styles on screen | `**bold**`, headings and code are shown as typed |
| Block properties | `key:: value` lines are imported as text and mean nothing |
| `SCHEDULED:`, `DEADLINE:`, `WAITING`, `CANCELED` | Kept as text |
| Queries | No way to list "all TODO under project X"; the task pages and search are what there is |
| A link with other text, `[[Page\|text]]` | Built as `[text]((Page))`: spec 0015, section 14 |
| Templates | None |
| Logseq database graphs | Their export is refused; only file graphs are imported |
| Linux | The terminal app was never tried there. The Flutter app is built for the Mac only |

---

## 7. Questions
The numbers stay as they were, so earlier answers still fit.

### Open: can wait
2. **Order of the big things** after files: the steps in *What the Mac app still lacks*, `lv-app`, sync. Your answer: "You can do 4th, 5th steps." All five are built.
4. **Obsidian folders.** Should `folder/Note.md` become the page `folder/Note` (the folders are the hierarchy, and every link is written again with its folder), or the page `Note` (folders are dropped, and two notes with one name need a rule)? **I recommend the first:** no note is lost.
5. **Obsidian headings.** Should the text under a heading become its children, or stay beside it as following blocks? **I recommend children:** it gives an outline you can open as a block view.
7. **Export** (not now)**.** Is a Markdown folder in Logseq's layout the right way out, behind a command and a `y`?
10. **Section 6.** Which of these gaps do you want in this spec, and which can wait?

Questions 11 and 12 are in section 8.

### Answered
1. **Which GUI:** Flutter, for desktop and mobile, the Mac first. `gpui` for the desktop may come later.
3. **The clipboard in the GUI:** the app keeps its own, as the terminal app does ("the clipboard can not be used").
8. **Backup:** moved to spec 0015.
13. **A phone app:** later, after the desktop app, from the same Flutter code.
14. **The tables for files:** yes, as in section 2.
6. **Obsidian links with other text:** they become `[shown text]((Note))`, the form you chose since (spec 0015, section 14).
15. **Upgrade an existing database:** no, a fresh one is created.
9. **Obsidian import or export first?** Export is not worked on now.
16. ***Save a copy…* for a file:** no. "we will not work on any kind of export system at the moment in 0014".
17. **Delete unused files by itself:** no, they stay until someone deletes them in the list of files.
18. **The form `((file:id))`:** yes, with the name only in the table.

---

## 8. An auth app

Your words: "one more feature will be 2 step auth. The Auth app. Now a days people have to trust some tech gain to keep backup in their server they access from phone. We will solve that problem for ever."

### What it is
- The 6-digit codes that websites ask for as a second step. A site gives a secret once, as a QR code; from then on the app shows a new code every 30 seconds.
- **The secrets live in the database,** encrypted like everything else, and travel in the sync folder of spec 0015. Nobody's server holds them.

### How it would work
- **Adding an account:** drag an area over the QR code on the screen, with the screenshot tool of section 2. Or type the secret.
- **Using it:** a list of accounts, each with its current code and the seconds left.
- **The codes follow the common standard (TOTP),** so every site that works with other auth apps works with this one. The standard uses an old hash, SHA-1, and the sites decide that, not us. In this use it is still held to be safe.
- **New crates,** to be named before adding: one for the codes, one to read a QR code from a picture.

### What must be true first
- **Recovery must work.** Losing notes is bad; losing these secrets locks a person out of their accounts. This feature comes after spec 0015 is built and tested, not before.
- **The phone app.** Most people need the code while away from their computer. It comes from the same Flutter code, after the desktop app.
- **One place for everything is a trade.** If the secrets sit in the same vault as a person's passwords or notes, one stolen password opens both steps. The manual should say so plainly.

### Questions
11. **Copying a code** (your answer: decided while building the feature). Typing 6 digits by hand works. Copying needs the system clipboard, which today only a web address may reach. Allow it for codes, cleared after 30 seconds?
12. **Where do the accounts live:** a list of their own in the app, or a kind of block on a page?
