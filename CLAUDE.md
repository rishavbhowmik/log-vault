# Rules

- Build features from `docs/specs/`. Ask if unclear.
- `docs/specs/` is a temporary development log, not documentation. The lasting docs are `docs/concepts.md` (how and why everything works, in detail), `docs/architecture.md` and `docs/manual.md` (short). Keep them plain and true; update them with the code.
- Check crate APIs in `~/.cargo/registry/src/` or `docs/vendor/`. Don't guess.
- No plaintext journal data outside the database. No custom crypto.
- Use `ratatui::crossterm`, never a separate `crossterm` dependency.
- No `unsafe`. Clippy must be clean.

# One rule, one place

- `docs/architecture.md`, *Where rules live*, is the rule map: for each rule, where it is decided, where else it is written, its tests, and its doc headings.
- Before changing behaviour, find the rows that name the code you will touch. Read each whole row. Change every place in it in the same change.
- One rule has one owner: text rules in `lv-core`, stored-data rules in `lv-store`. Call the owner. Don't write its check, format, number or message again.
- If a copy must stay, list it in the row with its kind, and add a test that it agrees with the owner.
- A new rule, public item or doc heading goes in a row. `cargo test -p log-vault --test map` must pass. Never loosen that test to make it pass.
- Code and lasting docs never cite a spec. Name the heading in `docs/concepts.md` or `docs/manual.md`.
- Old specs are not edited. A new spec says which earlier spec statements it overrides.
- If two places disagree about a rule, stop and ask which is right.
- End a change by saying what moved: the rule, the other places in its row, the tests, the docs.
