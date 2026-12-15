# log-vault

Encrypted terminal journal, inspired by Logseq. Everything lives in one encrypted SQLite file, and you can import a Logseq file-graph export.

```sh
cargo run -p log-vault                             # Ctrl-Q quits
cargo run -p log-vault -- --import <file.edn>      # from a Logseq file-graph export
cargo test
```

Your journal lives in `~/.local/share/log-vault/log-vault.db`. First start: choose a password. After that: type it.

**From Logseq:** in Logseq, `…` menu → *Export graph* → **EDN** gives you one `.edn` file. Pass it to `--import` as above. It goes into a new graph that you name on the unlock screen; your other graphs are not touched. Steps and what is converted: `docs/manual.md`, *Import from Logseq*.

Docs: `docs/manual.md`, `docs/concepts.md`, `docs/architecture.md` · Specs: `docs/specs/`
