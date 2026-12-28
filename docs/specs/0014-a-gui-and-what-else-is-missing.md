# 0014 — A GUI, and what else is missing to replace Logseq

Status: to be discussed. Nothing is decided or built. Sections 2 to 5 are my proposals; section 7 has the questions for you.

Contents: 1 Your words · 2 A GUI · 3 Import from Obsidian · 4 Export · 5 Backup · 6 Other gaps · 7 Questions · 8 An auth app

---

## 1. Your words
- "we can also create specs 0014 now that is features that don't make us replacement for logseq yet."
- "we haven't tested import from obsedian. (it doesn't have date journal system, but we still have nested page system, and pages can store their own data & our full text search is free)"
- "another feature is how do we export?"
- "how do people keep backup? (I thought about many ideas, but couldn't think of any sensible one, since privacy is important)"
- "infact 0014 should talk about entire GUI because, then we can also support images. normal people can use it too."

---

## 2. A GUI

### Why
- **Normal people.** A terminal app with EDIT and NAV modes is for people who live in a terminal. Everyone else needs a window, a mouse that selects text, and menus.
- **Images.** A terminal can't show them in a way that works everywhere.
- The terminal app stays. Both open the same database file.

### What it must keep
| Rule of the project | In a GUI |
|---|---|
| One encrypted file; no plain journal text outside it | The same text database and the same `lv-store`. Images are encrypted too, inside the same database, cut into segments (spec 0015) |
| The app never talks to the network | The same. No updates check, no fonts or scripts loaded from outside, no statistics |
| The same behaviour as the terminal app | Both use the shared core of spec 0013, section 8 |
| No custom crypto | Nothing new: SQLCipher as today |

### What kind of GUI
**Your plan:** "my current plan is to build a desktop app using gpui, but I also considered https://nsh.dev/docs/ -> which could make mobile apps & webapps consistent & easy (though visually they will look very different so their developement will differ & done later)."

So: a desktop app first, in `gpui`. Phone and web come later and are built apart.

| | `gpui` | Native Shell (nsh.dev) |
|---|---|---|
| What | The GUI library of the Zed editor, in Rust. It draws everything itself, on the graphics card | A "Rust-first native UI framework": one model of components, drawn by each system's own views |
| Systems | Mac, Linux, Windows | Mac, Windows, Linux, iOS, Android, web. Its docs also list a terminal target (through `ratatui`) and a `gpui` target |
| App code | Rust | Rust, or TSX with Rust crates called from it |
| Our core | Called directly: it is Rust | Called directly from Rust |
| State | Carries a large editor in daily use | Version 0.11.1; its docs don't say how stable it is |
| License | Apache-2.0 | Apache-2.0 |

What I know of Native Shell is only what its docs say, read once. Nothing of either is tried for this project.

- **What `gpui` means for us:** one language and no web technology. Text editing is the risk: `gpui` gives text drawing and input, and the outline editor on top is ours to build. Input methods and screen readers need a check early.
- **What stays true for both:** the screens are built on the shared core of spec 0013, section 8. Then a second front end later (phone, web) reuses the core and only the screens differ, which is what you describe.
- **To check before the first screen:** the `gpui` version on crates.io and what it pulls in; how it shows images; typing in an input method.

**Also kept in mind: Flutter over our Rust core.** Your words: "I think https://pub.dev/packages/flutter_rust_bridge can be kept in mind for making the GUI."
- **For:** one app for desktop and phone, with text input on phones already solved. The auth app of section 8 needs a phone.
- **Against:** the screens are in Dart, a second language, and a bridge sits between them and the core. The outline editor is still ours to build.
- **The bridge:** `flutter_rust_bridge` writes the Dart side of our Rust functions. On pub.dev: version 2.13.0 (August 2026), MIT license, marked a Flutter Favorite, for Android, iOS, Mac, Windows, Linux and web.
- **What it asks of the core:** plain functions and plain data, no terminal types. That is the shared core of spec 0013, section 8, so that work serves `gpui`, Flutter and Native Shell alike.
- **Not checked:** building SQLCipher for iOS and Android, and whether the database can work on the web at all.

The three kinds I had listed before your answer, for the record:

| Choice | For | Against |
|---|---|---|
| **A web view around our Rust core** (for example Tauri) | The best text editing there is: input methods for every language, spell check, selection, screen readers, images, all for free. Looks like a normal app | A second language (the screens are HTML and JavaScript). A large build tool chain. The web view must be locked down so it can load nothing from outside |
| **A GUI in Rust** (for example `egui` or `iced`) | One language, one small program, no web technology | We would build the outline editor's text handling ourselves. Input methods and screen readers are weaker. More work for a worse editor |
| **The system's own toolkit** (SwiftUI on a Mac) | The best result on that one system | One system only; Rust core behind a bridge |

`gpui` is the second kind. **My recommendation now:** start with one small screen in `gpui` (open a page, type in blocks, show an image), because text editing is the whole app and that screen shows early how much is ours to build. Every crate it needs is named before it is added.

### Images
- **Stored encrypted,** inside the database, cut into segments (spec 0015, section 7). A block refers to an image by its id, as it refers to a block.
- **How they get in:** paste, or drag a file into the window.
- **In the terminal app:** a block shows `[image: name]`.
- **Costs to know:** the data grows by the size of the images, and an outsider can see how many megabytes of images each month has. An export (section 4) writes them as plain files into `assets/`, as Logseq does.
- **A new schema number,** so by today's rule an old database must be created again and imported. With real users that needs a real migration first.

### Screenshots
Your words: "in mac when you do cmd+shift+4 it takes screen shot of area you want and stores it on disk. our screenshot feature stores it directly into log-vault db."

- **A shortcut in the desktop app:** drag an area, and the picture goes into the open block as an image. It is never a file on disk and never on the system clipboard.
- **It must be taken in memory.** The system's own `screencapture` tool writes a file, which breaks "no plain journal data outside the database". So the app asks the system for the pixels itself. On a Mac that needs the user's *Screen Recording* permission. Not checked: which Rust crate does this well on Mac, Windows and Linux; it is named before it is added.
- **The system's own shortcut still writes to the Desktop.** We can't change that; the manual says to use ours.

### What changes for our rules
- **The system clipboard.** Today only a web address can reach it, because "the clipboard can not be used, because this is privacy focused tool". Normal people expect copy and paste between apps. This needs your decision (question 3).
- **Selecting with the mouse** across blocks: the terminal app can't; a GUI must.
- **Recording tests.** The end-to-end tests drive a terminal. A GUI needs its own way; the shared core keeps its tests.

---

## 3. Import from Obsidian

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
| `[[Note\|shown text]]` | We have no link with other text | Question 6 |
| `[[Note#Heading]]` | `[[Note]]`; the heading part is dropped | |
| `^id` at the end of a paragraph, and `[[Note#^id]]` | A block reference `((id))` to that block | |
| `![[Note]]` (a note shown inside another) | A plain link `[[Note]]` | |
| Pictures and other files | Not imported. The message says how many were left out | |

### How it would be built
- **A new reader in `lv-import`,** beside the Logseq one. It returns the same pages and blocks, so `lv-store` and the app's import form don't change.
- **The command:** `log-vault --import <folder>`. A folder means a Markdown vault; a `.edn` file means Logseq, as today.
- **No new crate, as far as I can see.** The reader needs only lines, indentation, headings and links, which `lv-core` already reads. If Markdown turns out to need a real parser, I will name the crate and ask first.
- **The same reader would take a Logseq file graph** (its `journals/` and `pages/` folders) and our own export (section 4). That makes one test possible: export, import again, compare.
- **Tests:** a small made-up vault written by the test into the temp folder. Never a real vault.

---

## 4. Export

### Why
- Without a way out, nobody should trust the app with years of notes. An export is what makes "replacement for Logseq" honest.

### The conflict with our own rule
- The rule today: "No plaintext journal data outside the database."
- An export in Markdown breaks it on purpose. So it must be something only you start, never something the app does by itself, and it must say what it does.

### Proposal
- **`log-vault --export <folder>`.** It asks for the password, then writes every graph as Markdown.
- **The layout is Logseq's file graph:** `<folder>/<graph>/journals/2026_12_27.md` and `<folder>/<graph>/pages/<name>.md`. Logseq opens such a folder as it is. Obsidian opens it too.
- **The text is what we store already:** blocks as `- ` rows with their indentation.
- **Block references keep working:** a block that some `((id))` points at gets Logseq's line `id:: <id>` under it. Other blocks get none.
- **Safety:**
  - The folder must be new or empty, and is made readable only by you.
  - Before it writes, it says: `This writes your journal as plain text, not encrypted, to <folder>.` and waits for `y`.
  - Nothing else in the app ever writes journal text to a file.
- **Not in the app's screens.** A command line option can't be pressed by accident.
- **To check before building:** how Logseq writes a `/` and other special characters of a page name in a file name.

An **encrypted** export is not needed: that is the sync folder of spec 0015.

---

## 5. Backup

Moved to spec 0015, *Sync and recovery*. What stood here (monthly image packs, whole copies of the text database, no sync between two computers) is dropped.

Your words that led there:
- "how do people keep backup? (I thought about many ideas, but couldn't think of any sensible one, since privacy is important)"
- "I think you are confused about challanges in the backup. Unlike logseq we don't have small files that can be synced easily. speically after we give image support, DB is expected to grow into GBs. people keep backups in icloud google drive or git either we can think of some unified git based system to do it all. but question remains how will normal users manage it all?"

---

## 6. Other gaps
What Logseq has and log-vault doesn't, for you to pick from. Not proposals.

| Gap | Note |
|---|---|
| Change the password | Not possible today. With the key file of spec 0015 it rewrites one small file |
| Move a block to another page with its id | Today cut and paste makes a new block; references to the old one point at nothing |
| Select several blocks; move a block up or down | Only text inside one block can be selected |
| Fold a block's children | Long outlines can't be collapsed |
| Text styles on screen | `**bold**`, headings and code are shown as typed |
| Block properties | `key:: value` lines are imported as text and mean nothing |
| `SCHEDULED:`, `DEADLINE:`, `WAITING`, `CANCELED` | Kept as text |
| Queries | No way to list "all TODO under project X"; the Tasks box and search are what there is |
| A link with other text, `[[Page\|text]]` | See question 6 |
| Pictures and files | Text only; see section 2, *Images* |
| Templates | None |
| Logseq database graphs | Their export is refused; only file graphs are imported |
| Linux | Never tried |

---

## 7. Questions
1. **The GUI: answered.** A desktop app first, in `gpui`; phone and web later. Still open: `gpui`, or Flutter for desktop and phone together; and which desktop system first.
2. **Order of the big things.** The shared core (spec 0013, section 8), then the GUI, or export first? **I recommend export first:** it is small. Sync and recovery have their own order in spec 0015.
3. **The clipboard in a GUI.** May selected text be copied to the system clipboard there, as in every other app? **I recommend yes, in the GUI only,** and the manual says what that means.

Import, export and backup:

4. **Obsidian folders.** Should `folder/Note.md` become the page `folder/Note` (the folders are the hierarchy, and every link is written again with its folder), or the page `Note` (folders are dropped, and two notes with one name need a rule)? **I recommend the first:** it is what you described, and no note is lost.
5. **Headings.** Should the text under a heading become its children, or stay beside it as following blocks? **I recommend children:** it gives an outline you can open as a block view.
6. **Links with other text.** `[[Note|shown text]]` can become `shown text ([[Note]])`, or only `[[Note]]`. **I recommend the first:** nothing the writer wrote is lost.
7. **Export.** Is a Markdown folder in Logseq's layout the right way out, behind a command and a `y`?
8. **Backup.** Moved to spec 0015; its questions are there.
9. **Order of these two.** Which comes first: Obsidian import or export? **I recommend export first:** it protects notes people already have in the app.
10. **Section 6.** Which of these gaps do you want in this spec, and which can wait?

---

## 8. An auth app

Your words: "one more feature will be 2 step auth. The Auth app. Now a days people have to trust some tech gain to keep backup in their server they access from phone. We will solve that problem for ever."

### What it is
- The 6-digit codes that websites ask for as a second step. A site gives a secret once, as a QR code; from then on the app shows a new code every 30 seconds.
- **The secrets live in the database,** encrypted like everything else, and travel in the sync folder of spec 0015. Nobody's server holds them.

### How it would work
- **Adding an account:** drag an area over the QR code on the screen, with the screenshot tool above. Or type the secret.
- **Using it:** a list of accounts, each with its current code and the seconds left.
- **The codes follow the common standard (TOTP),** so every site that works with other auth apps works with this one. The standard uses an old hash, SHA-1, and the sites decide that, not us. In this use it is still held to be safe.
- **New crates,** to be named before adding: one for the codes, one to read a QR code from a picture.

### What must be true first
- **Recovery must work.** Losing notes is bad; losing these secrets locks a person out of their accounts. This feature comes after spec 0015 is built and tested, not before.
- **A phone.** Most people need the code while away from their computer. Without a phone app this serves only people who sign in at their desk.
- **One place for everything is a trade.** If the secrets sit in the same vault as a person's passwords or notes, one stolen password opens both steps. The manual should say so plainly.

### Questions
11. **Copying a code** (your answer: decided while building the feature). Typing 6 digits by hand works. Copying needs the system clipboard, which today only a web address may reach. Allow it for codes, cleared after 30 seconds?
12. **Where do the accounts live:** a list of their own in the app, or a kind of block on a page?
13. **A phone app: answered.** Later, after the desktop app, and built apart from it.
