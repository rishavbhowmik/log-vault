# log-vault

Encrypted terminal journal, inspired by Logseq. Everything lives in one encrypted SQLite file, and you can import a Logseq file-graph export.

```sh
cargo run -p log-vault   # Ctrl-Q quits
cargo test
```

Your journal lives in `~/.local/share/log-vault/log-vault.db`. First start: choose a password. After that: type it.

Docs: `docs/manual.md`, `docs/concepts.md`, `docs/architecture.md` · Specs: `docs/specs/`
