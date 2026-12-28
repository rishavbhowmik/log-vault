# log-vault

A journal for the terminal, inspired by Logseq. Everything is in one SQLite file, encrypted with SQLCipher (AES-256) and your password.

## A page for every day

Start it and today's page is there. Write a few short blocks, indent the details under them.

```
- 45 min morning practice
    - arrived tired, left calm
    - breath got short in [[Tree pose]]
- TODO hold the balance ten breaths longer
```

![Writing today's entry, then looking back at earlier days](docs/demo/journal.gif)

## Links, which a paper diary can't do

Write `[[Tree pose]]` or `#breath` in any entry. That page now collects every day that named it, so a pattern over months is one key away. Point at a single block of another day with `((`.

![A link is offered while typing; its page shows every day that named it](docs/demo/links.gif)

## Search while you type

Press `f` and type. Any part of a word finds it, in page names and in every block. On a journal of 55,000 blocks an answer takes under 40 ms.

![Searching a year of entries](docs/demo/search.gif)

## Private

Logseq gave us journals we own, as files on our own computer. But a personal computer is not a closed room any more, and those files are plain text for every program on it.

log-vault encrypts the whole file: text, page names, dates, the search index. The password is stored nowhere, and nothing readable of your journal is written outside that file.

![A line is written, then grep finds nothing of it in the file](docs/demo/private.gif)

## Try it

```sh
cargo run --release -p log-vault                          # Ctrl-Q quits
cargo run --release -p log-vault -- --import graph.edn    # bring your Logseq graph
```

First start: choose a password. After that: type it. Your journal is `~/.local/share/log-vault/log-vault.db`.

**Coming from Logseq:** `…` menu → *Export graph* → **EDN**, and pass the file to `--import`. It becomes a new graph; your other graphs are not touched.

## More

- `docs/manual.md`: every key and setting
- `docs/manual-gui.md`: the same for the Mac app, a trial in `gui/`
- `docs/concepts.md`: how and why it works
- `docs/architecture.md`: how the code is built
- `CONTRIBUTING.md`: working on it, the tests, and what to do when one fails
