# 0015 — Sync and recovery

Status: to be discussed. Nothing is built. **The layout of one file per block is not settled:** too many files (8.5). Sections 3 to 7 are your design, written out. Section 8 has what I would change, section 12 the questions for you.

Overrides: spec 0014, section 5 (*Backup*). The monthly image packs and the whole-file copies of that section are dropped.

Contents: 1 Your words · 2 The two goals · 3 The sync folder · 4 One file · 5 Keys · 6 Decoys · 7 Deleted blocks, media, a fresh folder · 8 What I would change, and why · 9 Two devices · 10 What the database needs · 11 What an outsider still sees · 12 Questions · 13 Rules touched, crates, tests · 14 Links with their own text (not about sync)

---

## 1. Your words
- "We are trying to solve 2 problems. 1 - sync across devices. 2 - Recovery when all devices died. Logseq users already have that comfort"
- "\"One computer at a time\" isn't a limitation of logseq. we are supposed to compete it"
- "What if we do incremental log dump for every block."
- "There will be an salt file too… The password first of all encrypts that salt file. Or doesn't. IDK what to do, I am not encryption expert."
- "Then that salt & password & block uuid can be used to create hash for those blocks."
- "Now to prevent anyone from gussing which block is which. everytime a block is updated. We update 12 more blocks (less if this is too expensive)."
- "What do we change during randome update? Well we re-encrypt the whole thing, new salt, fresh random bytes plan & fresh random bytes."
- "I don't want to use outdated encryption, use the new ones only… what ever is will available in rust, reliably."
- "I went to decoy idea, because it becomes a dilema that how much change do we backup? and this will get too big because we are supposed to encrypt images too. so I want decoy system & maintain it for each block, each file."
- "in manual, as SOP we can ask users to update their backup folder, to make this even more safe, so that no one can track which block was created when. Or we can create premptive blocks for for 1st line of each day journal."
- "in same session or same day, same set of files will be selected as decoys."
- "Deleted blocks will never deleted from backup. (if at all, we fully randomize their bytes)"
- "Media files will be segmented, even when storing them in sqlite. each segment will be treated like a block."
- "We will not keep decoys in fixed sizes, because consecutive_random_bytes's random value already make their file sizes very random."
- "decoy group be fixed for a configurable time. We will keep it for 1 week by default. (and suggest people to rebuild backups folders every month)"
- "the backup flow has to be non blocking too, infact it needs a FIFO queue, because doing so much encryption will take some time."
- "The backup plan may not be perfect yet, because it still creates a lot of files. Which is actually fine when uploading the changes, but slow when downloading the changes. Imagine a 10year journal, one has to maintain 10s of thousands of file on icloud. So we still ahve to think about better ways."
- "\"update the backup folder\" doesn't have that limitation… how would cloud provider track the fresh back created by logvault."

---

## 2. The two goals
1. **Sync across devices.** Every device can be used, also offline. The changes merge.
2. **Recovery when all devices died.** A new computer, the folder and the password bring everything back.

Both come from one thing: a **sync folder** of encrypted files that the user's own file service keeps in step (iCloud Drive, Google Drive, Dropbox, Syncthing, a USB disk, git). log-vault itself never talks to the network.

The database of each device stays as it is: one SQLCipher file, private to that device, never inside the sync folder.

---

## 3. The sync folder
**One file for each block.** The folder always holds the newest state of every block, so it is complete on its own and it does not grow with every edit.

```
sync folder/
  key                 the key file (section 5)
  9c/9c41…e07a        one block
  3f/3fa2…11bd        one segment of an image
  …
```

- **A file's name** is a keyed hash of the block's id. Without the key, a name says nothing, and nobody can test whether a known id is in the folder.
- **Pages and graphs** are not files. Each block's file carries its page, its place and its graph (section 4).
- **A media segment is a block** as far as the folder goes (section 7).

---

## 4. One file
Your layout, with the names used below:

```
file {
  salt                          public, new at every write
  encrypted {
    header { random_run: u8, payload_run: u8 }
    random_run random bytes, payload_run bytes of payload,
    random_run random bytes, payload_run bytes of payload, …
  }
}
```

- **Every write is new from the first byte:** new salt, new header values, new random bytes. Two writes of the same block share nothing an outsider can see.
- **Sizes vary by themselves.** The two header values are random, so the file's size changes with every write, whether the text changed or not. No fixed sizes.
- **The random bytes are inside the encryption.** They are filler: the cipher already makes everything look like noise, and the filler hides the length.
- **The payload:** block id, graph, page name, parent block, order, text, edit time, a version (section 9), and whether the block is deleted.

---

## 5. Keys
Your question "the password encrypts the salt file, or doesn't" has a standard answer:

```
key file {
  salt                          public; a salt need not be secret
  master key, encrypted with a key made from password + salt
}
```

- **Password → key** is made slow on purpose, so that guessing passwords is expensive. It runs once, when the app opens.
- **The master key** is 256 random bits. Every file's key and every file's name come from it, with the file's salt and the block's id.
- **Not** password + salt + id for each block directly: the slow step would then run once per block, thousands of times.
- **Changing the password** rewrites only the key file.
- **A recovery code,** shown once to print, opens a second copy of the master key. Without password and code the notes are gone.

Ciphers, from your "use the new ones only":

| Job | Proposal | Crate |
|---|---|---|
| Password → key | Argon2id | `argon2` |
| Encrypting a file, and noticing any changed byte | XChaCha20-Poly1305 | `chacha20poly1305` |
| Names, and keys from the master key | BLAKE3 with a key | `blake3` |

Not checked yet: the crates' current versions, their audits, and whether fewer crates can do it. None is added before you say yes to each.

---

## 6. Decoys
- **When a block is written, 12 other files are written too:** read, and encrypted again with a new salt and new filler. Fewer if 12 costs too much (question 3).
- **A block's group of 13 is fixed for a set time: 1 week by default, and it can be changed in the config.** Editing one block five times in that week rewrites the same 13 files five times. The real one can't be told from the 12. After that time the groups are made anew.
- **A decoy's content does not change.** Only its bytes and its size do.
- **Blocks made ahead.** A new block means a new file, and a new file shows that something was written that day. Your idea of making the first block of each day's journal ahead removes that for journals. The general form: keep a stock of empty files, and a new block takes one of them over (question 5).

---

## 7. Deleted blocks, media, a fresh folder

### Deleted blocks
- **The file stays.** A deleted block's file is never removed, so the folder doesn't show that something was deleted, or when.
- It is written again like any other file, among the decoys.

### Media
- **A media file is cut into segments, in the database too.** Each segment is a row there and a file in the folder, handled like a block: its own name, salt, filler and decoys.
- The segment size is open (question 4).

### A fresh folder
- **A command writes the whole folder again:** every file, with a new name, a new salt and new filler, into a new folder. The old folder is then deleted by the user.
- **The new folder has no history.** Every file in it is the same age. Nothing links a new file to an old one: the names, the bytes and the sizes all differ. A provider can't follow blocks from the old folder into the new one.
- The manual gives it as a routine: once a month.
- Two things it needs: the files are written in a shuffled order, not in page order; and the key file gets a new value for names, which the other devices pick up from it.

---

## 8. What I would change, and why
Four points where I'd build it a little differently, or did before your answer. Each is a question in section 12. 8.1 is decided; the others are not.

### 8.1 How long a decoy group lasts (decided)
- **Decided: a set time, 1 week by default, configurable. A fresh folder is suggested once a month.**
- **What that leaves open:** a block edited in two different weeks of the same folder is in two different groups, and the one file in both is the real one. So within one folder's life, an outsider can find blocks that were edited in more than one week. A fresh folder ends that.
- **One setting closes it:** a group time as long as the folder's life (a month, if the folder is made fresh monthly). The config allows it. The default is 1 week: your answer.
- The price of any group: one edit in each of 10 groups is 130 small files. For text that is little.

### 8.2 A deleted block needs a marker, not pure random bytes
- With pure random bytes, another device can't tell "deleted" from "damaged", and the block would come back from that device's database.
- **Fix:** the file holds an encrypted "deleted" mark, with filler like any other. From outside it looks the same as every other file. Your aim is kept.
- The price you already accept: a deleted 2 GB video keeps its files. A marker file is small, so the space of text and media is in fact given back, and only the count of files stays.

### 8.3 Random sizes: right for text, costly for media
- **For text your choice is the better one.** With fixed sizes, a real edit that grows a block would change that one file's size and give it away. With a new random size at every write, all 13 change.
- **What it does leak:** a file written many times shows many sizes, and the smallest seen comes close to the true length. That tells roughly how long a block is, not what it says or when it changed. I'd accept that.
- **For media the filler must be capped.** With two random bytes as the ratio, a 1 MB segment could become 255 MB. All segments have the same true size anyway, so I'd give them little filler, say up to 10%.

### 8.4 Two devices must not write the same file
- A file service that gets the same file from two devices keeps one and drops the other, or makes `name (1)` copies. Decoys make this common: both devices rewrite the same files all day.
- **Fix:** a file's name also comes from the device that wrote it. A device writes only its own files. If the laptop edits a block that the desktop's file holds, the laptop writes a file of its own, and the desktop later turns its file into a "moved" mark (small, with filler).
- Then no two devices ever write one file, and no file service has anything to settle.

### 8.5 Too many files (open, your point)
**The problem:** one file per block is fine for uploading, where a save touches a few files. It is slow for downloading, above all on a new device, which needs every file.

| Example | Files |
|---|---|
| 10 years, 10 blocks a day | about 36,500 |
| 1 GB of media in segments of 256 KB | about 4,100 more |

Deleted blocks keep their files too, so the number only grows.

**Directions to think about.** None is worked out or chosen:
1. **One file per decoy group, not per block.** The 13 blocks of a group are always written together, so they could be one file: a thirteenth of the files, and about the same bytes written per edit. An outsider sees that the group changed, as now. Bigger groups mean fewer files and more bytes per edit. To work out: the weekly change of groups would then move blocks between files.
2. **Small files for what is new, large ones for what is old.** Blocks not touched for a long time are gathered into large files, for example by the monthly fresh folder. To work out: what an edit to an old block does, and what it shows.
3. **A fast way in for a new device.** The folder also holds one large file with everything up to some day. A new device reads that, then only what came later. It costs the space twice, and doesn't lower the number of files.

**To measure before choosing:** how long iCloud Drive and Google Drive take to bring 1,000, 10,000 and 50,000 small files to a new device, with made-up data.

---

## 9. Two devices
How a device takes in what another wrote:

| Case | Result |
|---|---|
| Different blocks changed | Both are kept |
| The same block's text changed on both | Both texts are kept, one marked for you to settle |
| Deleted on one, edited on the other | The edit wins; the block comes back |
| Moved to two places | The later move wins |
| The same new page on both | One page, with the blocks of both |

- **Every block has a version:** a count per device of the writes it has seen. From two versions the app knows if one came after the other, or if both were made apart. A wrong clock can't hide a conflict.
- **When:** on start, after a pause in typing, on quit, through the queue below.
- **A new or dead device:** read every file, build the database, done. That is goal 2.

### The queue (your rule)
Writing to the folder never makes the editor wait. A save goes to the database as today and returns at once; the folder is written afterwards, by a worker of its own, in the order the saves came.

- **First in, first out.** What was saved first reaches the folder first.
- **The queue is a table in the database,** and a save adds to it in the same transaction as the text. So a save and its place in the queue can't come apart, and a crash or a closed window loses nothing: the next start carries on.
- **The queue holds block ids, not text.** The text is read when the block's turn comes. A block saved five times before its turn is written once, with its newest text. No plain text waits anywhere outside the database.
- **A group is written once per turn.** If three waiting blocks share a group, the 13 files are written once for all three.
- **Quit does not wait.** What is left is done at the next start. The bottom bar says how much waits, for example `sync: 40 waiting`, and a person who wants it done before closing the lid can see when it is.
- **Reading goes through the same worker:** what other devices wrote is taken in between writes, never at the same time as one.
- **A failure** (folder gone, disk full) leaves the queue as it is and shows a message; the worker tries again later.
- **A fresh folder** is one long job in the same queue. Saves made meanwhile wait behind it.

Where the time goes is not measured. The cipher itself is fast; I expect reading the decoys and writing many small files to cost more. The queue is right in either case.

Not checked: a second connection to the SQLCipher database for this worker, beside the one the app has.

---

## 10. What the database needs

| Today | Needed |
|---|---|
| Every block has a lasting id | Good as it is |
| A deleted block is gone without a trace | A record that it was deleted |
| A page is known by its name only | Decide: page name in each block's file, or a lasting page id (question 8) |
| Block order is 0, 1, 2… | An order that survives blocks added on two devices |
| `edited` changes only with the text | A version that also counts moves |
| No media | A table of segments |
| Nothing waits for a folder | A table for the queue (section 9) |

**These should come before the first release.** Now they are a schema change; later they are a migration of real journals.

---

## 11. What an outsider still sees
Whoever can read the folder, or runs the file service:
- about how many blocks there are, and how much media in total;
- when files are written, so when the app is in use;
- how many devices write, if 8.4 is taken;
- that a large media file was added, by the count of new files, unless the stock of empty files covers it.

They don't see: any text, any name, which file is which block, which of 13 files changed, or (after a fresh folder) how old anything is.

A provider that kept records of the old folder still knows that folder's past. It can't tie it to the new one.

---

## 12. Questions
1. **The three ciphers and crates of section 5:** yes to each? This also needs your word on the rule "No custom crypto" (section 13).
2. **Decoy groups: decided.** Fixed for a configurable time, 1 week by default; a fresh folder is suggested monthly. The default stays 1 week (your answer); what that leaves open is in 8.1.
3. **How many decoys:** 12 for text. For media I'd take fewer, 1 or 2 per segment: a segment is never edited, so there is no edit to hide, only the day it was added.
4. **Segment size for media.** I'd start with 256 KB: small enough that a photo is a handful of files.
5. **A stock of empty files** for new blocks, in place of only the first journal block of each day?
6. **Deleted block: a "deleted" mark with filler (8.2),** in place of pure random bytes?
7. **A device's own files (8.4)?**
8. **Pages:** is a page still known by its name only? Then a rename on one device while the other adds blocks under the old name gives two pages, to be merged by hand. A lasting page id avoids that.
9. **The same password** for the database and the sync folder?
10. **Fewer files (8.5):** which direction? This comes before any building, because it changes the file layout.
11. **Order of work:** the database changes of section 10 first, then one device writing and reading its own folder (that is recovery), then two devices.

---

## 13. Rules touched, crates, tests
- **"No custom crypto."** The ciphers are standard and come from known crates. The file layout, the filler and the decoys are our own. I read the rule as being about ciphers, but it is your rule: please say so, or change its wording.
- **"No plaintext journal data outside the database."** Kept: everything in the folder is encrypted. The rule's wording needs "and the sync folder".
- **The README and `concepts.md`** say the journal is one encrypted file. That becomes: one file on the device, and an encrypted folder if sync is on.
- **Rule map:** new rows for the file layout, the keys, the decoy rule and the merge rules, each with one owner in `lv-store` or a new crate.
- **New crates:** `argon2`, `chacha20poly1305`, `blake3` (section 5). None added yet.
- **Tests:** two databases in the temp folder with random edits, deletes and moves on both, synced in every order: both must end the same. A folder alone must rebuild the database. The app killed with a full queue must finish it at the next start, in order. A changed byte in any file must be noticed. No test touches a real cloud folder.
- **Not known yet:** how each file service treats thousands of small files that change often; how fast a folder of 100,000 files is read.

---

## 14. Links with their own text
Not about sync; written here because you asked for it here. **Built.**

Your words: "we can support `[<text>]((link or reference))` syntax, which looks similar to markdown link `[]()`, but `(())` is meant for internal refrence. (that means both flutter & TUI code has to accomodate it)"

### What it does
| You write | Points at |
|---|---|
| `[how I started]((6b15846e-…))` | a block |
| `[the plan]((file:6b15846e-…))` | a file (spec 0014, *Files*) |
| `[my teacher]((Alicia Keys))` | a page, by its name |

Only the text in `[ ]` is shown, as a link. Without `[text]` nothing changes: `((id))` shows the block's first line, `((file:id))` the file's name, and `((some words))` stays plain text.

### Rules
- **The text** is not empty and has no `[`, `]` or line break. So `[[Page]]((id))` stays what it is today: a page link, then a block reference.
- **Nothing between `]` and `((`.** With a space it is plain text and a normal reference.
- **What is inside `(( ))`** is read as an id first, then as `file:` and an id, then as a page name. It ends at the first `))`, so a page with `))` in its name can't be linked this way. A `)` that was opened in the name belongs to it. A name that starts with `(` or `file:` can't be linked this way either.
- **It counts as a link** like the others: it makes the page if it doesn't exist, it is in the reference index, it shows under *Linked references*, and it counts for heat.
- **A rename rewrites the page name inside it** and leaves the text. If the new name doesn't fit, the link becomes `[[new name]]`.
- **Not in code,** as for all links.
- **A target that is gone:** the text is still shown, dim.
- **Search** finds the text in `[ ]`, since it is in the block. It also finds a page name inside `(( ))`.

### What each part has to do
| Part | Work |
|---|---|
| `lv-core` | Read the form, once, for both apps. The owner of the rule |
| `lv-store` | The indexes and the rename take it in. The schema number changes, because what counts as a link does. Best done together with files, so you create a fresh database only once |
| `lv-import` | Logseq has `[text](((id)))` and `[text]([[Page]])`. They become this form |
| Terminal app | Draw it, open it, offer it in the list of links, copy it |
| Mac app | Draw it as one unit, like a block reference. Open it by `Cmd`+click and the right-click menu |

### Questions, answered
You told me to build it; I followed my recommendations. In 15, blocks and pages come in one list; files after `[text]((file:`. The schema number is now 8.

12. **A page inside:** `[text]((Page name))`, as above, or `[text](([[Page name]]))`? **I recommend the first:** shorter, and closer to what you wrote.
13. **How do you change the text in the Mac app?** There the link is one character for the cursor, so its text can't be typed into. **I recommend an entry in the right-click menu,** *Edit link text*.
14. **In the terminal app,** `((id))` is always drawn 40 columns wide, so no line moves when you start editing. Here the stored form is much longer than its text. Draw only the text, and accept that lines can move when you edit? **I recommend yes:** padding would leave a gap of 40 columns or more in the middle of a sentence.
15. **Typing it:** should `[text]((` open the suggestions, with pages, blocks and files? **I recommend yes.**
