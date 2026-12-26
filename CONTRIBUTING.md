# Contributing

How to build log-vault, how it is tested, and what to do when a test fails.

## Build and run
You need Rust 1.90 or newer and a C compiler (SQLCipher is built from source).

```sh
cargo run -p log-vault -- /tmp/trial.db
```

**Always give a path while you work on the code.** Without one the program opens your real journal, `~/.local/share/log-vault/log-vault.db`. The tests never touch it. The settings in `~/.config/log-vault/config.toml` are still yours: with `XDG_CONFIG_HOME=/tmp/trial` in front, those are separate too.

`docs/manual.md` says what the program does, `docs/concepts.md` why, `docs/architecture.md` how the code is built.

## The tests
| Tests | What they check | Run |
|---|---|---|
| **Rules:** in each crate | One rule at a time: links, names, blocks, the database, the import | `cargo test` |
| **Flows:** `crates/log-vault/tests/flows.rs` | The app's logic with a real encrypted database, without a terminal. Edge cases go here: they are fast. | `cargo test` |
| **End to end:** `e2e-tests/` | The built program in a terminal session, as the manual describes it, and the database file afterwards | `cargo test --manifest-path e2e-tests/Cargo.toml` |

Before you send a change, both commands pass, and so do these:

```sh
cargo fmt --check
cargo clippy --workspace --all-targets
```

`e2e-tests` is a workspace of its own: run `cargo fmt` and `cargo clippy` in that folder too.

## An end-to-end test
It does what a user does: starts the program, presses keys, looks at the screen.

```rust
/// *Search*: a word finds the day it was written on.
#[test]
fn a_word_is_found() {
    let app = App::create("a_word_is_found"); // a new database, today's journal
    app.type_text("calm practice before work");
    app.key("Escape");
    app.see(" NAV ");
    app.key("f");
    app.type_text("calm");
    app.see("calm practice before work");
    app.key("Escape");
    app.finish(GRAPH, &today(), "- calm practice before work", &["calm practice"]);
}
```

- `App` is in `e2e-tests/src/lib.rs`. The name you give it is the name of the test.
- `see` waits for a text. Never sleep.
- `finish` quits, checks the database file, looks for readable text in every file, and starts the program again.
- Each test has its own temp folder as home folder. No test can reach your journal, your settings or your browser.

**Adding a feature:** write it in `docs/manual.md`, write the scenario, and add a line to `e2e-tests/src/manual.rs`. A test fails if a heading of the manual has no scenario.

## When a test fails
Open **`e2e-tests/report/report.md`** in any Markdown viewer. The tests write it on every run. For each failed test it shows:

- what was expected, and the line of the step that failed;
- the heading of the manual the test follows;
- **a GIF of what the program did** until then;
- the last screen, as text.

**The GIFs are for you, not for an AI agent.** Reading them costs many tokens, and the text beside them says the same. `CLAUDE.md` tells an agent to leave them alone, and `.claude/settings.json` makes Claude Code ask you before it opens one.

The folder is not in git. Each test is shown as its last run left it, so running one test again updates only that one:

```sh
cargo test --manifest-path e2e-tests/Cargo.toml --test links block_view
```

## Manual, program and test agree
A test checks what the manual says, not what the program happens to do. If they differ:

- **the program is wrong:** fix it. If that is for later, leave the test as the manual says and mark it `#[ignore = "what is wrong"]`. Never bend a test to make it pass;
- **the manual is wrong:** correct the manual, and the test with it.

The ignored tests are the known faults (none at the moment). To see them, each with its GIF in the report:

```sh
cargo test --manifest-path e2e-tests/Cargo.toml -- --ignored
```

## One rule, one place
`docs/architecture.md`, *Where rules live*, lists every rule: where it is decided, its tests, and where the docs state it. Before you change a behaviour, find its row and change every place in it. `cargo test -p log-vault --test map` fails if a name in the list no longer exists, or if something new is in no row.

## The GIFs in the README
They are recorded from four tests, `e2e-tests/tests/readme.rs`. After a change to how the app looks:

```sh
LV_RECORD=1 cargo test --manifest-path e2e-tests/Cargo.toml --test readme -- --test-threads=1
```
