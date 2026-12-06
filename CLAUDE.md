# Rules

- Build features from `docs/specs/`. Ask if unclear.
- Keep `docs/concepts.md`, `docs/architecture.md`, `docs/manual.md` short, simple, and true. Update them with the code.
- Check crate APIs in `~/.cargo/registry/src/` or `docs/vendor/`. Don't guess.
- No plaintext journal data outside the database. No custom crypto.
- Use `ratatui::crossterm`, never a separate `crossterm` dependency.
- No `unsafe`. Clippy must be clean.
