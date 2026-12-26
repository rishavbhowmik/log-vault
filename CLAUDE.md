# Rules

- Build features from `docs/specs/`. Ask if unclear.
- Never commit, stage or push. I review the diff and commit myself. When I ask, give me a commit message.
- Never open, copy or change my real database (`~/.local/share/log-vault/`) or a Logseq export file. Tests and trial runs use a new database in the temp folder.
- Name every new crate, and why it is needed, before adding it.
- `docs/specs/` is a temporary development log, not documentation. The lasting docs are `docs/concepts.md` (how and why everything works, in detail), `docs/architecture.md` and `docs/manual.md` (short). Keep them plain and true; update them with the code.
- Check crate APIs in `~/.cargo/registry/src/` or `docs/vendor/`. Don't guess.
- No plaintext journal data outside the database. No custom crypto.
- Use `ratatui::crossterm`, never a separate `crossterm` dependency.
- No `unsafe`. Clippy must be clean.
- Never open a GIF (`e2e-tests/report/`, `docs/demo/`), or turn one into images to look at, unless I ask for it. They are for people and cost many tokens. When a test fails, read the text in `e2e-tests/report/report.md`: it has the message, the line and the last screen.

# One rule, one place

- `docs/architecture.md`, *Where rules live*, is the rule map: for each rule, where it is decided, where else it is written, its tests, and its doc headings.
- Before changing behaviour, find the rows that name the code you will touch. Read each whole row. Change every place in it in the same change.
- One rule has one owner: text rules in `lv-core`, stored-data rules in `lv-store`. Call the owner. Don't write its check, format, number or message again.
- If a copy must stay, list it in the row with its kind, and add a test that it agrees with the owner.
- A new rule, public item or doc heading goes in a row. `cargo test -p log-vault --test map` must pass. Never loosen that test to make it pass.
- `MAX_COPIES` in that test only goes down. If a new copy must stay, remove another copy in the same change, or stop and ask. Never raise the number yourself.
- Code and lasting docs never cite a spec. Name the heading in `docs/concepts.md` or `docs/manual.md`.
- A spec may be edited until its work is committed: to record my answers, and what was built differently. After that it is not edited. A new spec says which earlier spec statements it overrides.
- If two places disagree about a rule, stop and ask which is right.
- End a change by saying what moved: the rule, the other places in its row, the tests, the docs.

# Summary instructions

When compacting, keep these, in this order:

1. **My words.** Every instruction, correction and decision I gave, quoted, with what it was about. Never replace my words with your reading of them.
2. **What I approved, and what I did not.** For each piece of work: asked for, approved, or only proposed by you. An approval covers only what it named.
3. **Open questions** waiting on me, word for word, with your recommendation.
4. **State of the work.** Done, half done, not started. For half-done work: the exact next step.
5. **Checked or not.** For each claim "it works": which command proved it, or "not checked". Keep the last test, clippy and fmt results.
6. **Git state.** What is staged, unstaged, untracked. Nothing is committed unless I asked.
7. **Rules touched.** Which rows of the rule map in `docs/architecture.md` changed or are affected, and which places in them have not moved yet.
8. **Things not to touch,** and why (my real database, export files, files I said to leave).
9. **Mistakes made and my reaction,** so they are not repeated.
10. **Paths and names:** files changed, new functions, test names. No code bodies unless a fix depends on the exact text.

Leave out: tool output, file dumps, how you searched, and anything already in the repo's docs or specs (point to the file instead).
Plain short sentences. If something is uncertain, say so; don't smooth it over.
