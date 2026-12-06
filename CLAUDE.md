# Rules

- Build features from `docs/specs/`. Ask if unclear.
- `docs/specs/` is a temporary development log, not documentation. The lasting docs are `docs/concepts.md` (how and why everything works, in detail), `docs/architecture.md` and `docs/manual.md` (short). Keep them plain and true; update them with the code.
- Check crate APIs in `~/.cargo/registry/src/` or `docs/vendor/`. Don't guess.
- No plaintext journal data outside the database. No custom crypto.
- Use `ratatui::crossterm`, never a separate `crossterm` dependency.
- No `unsafe`. Clippy must be clean.
