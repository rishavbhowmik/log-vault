//! The report of the end-to-end tests: `e2e-tests/report/report.md`, with a
//! GIF for each test that failed.
//!
//! The tests write it themselves, so a plain `cargo test` is enough. Each
//! test leaves its result in `parts/`, in place of the one of its last run,
//! and the report is put together again from all of them. The folder is not in
//! git.

use std::cell::RefCell;
use std::fmt::Write as _;
use std::fs;
use std::panic::PanicHookInfo;
use std::path::{Path, PathBuf};
use std::sync::Once;

use crate::manual::SCENARIOS;

/// What stands in the first line of a part.
const PASSED: &str = "passed";
const FAILED: &str = "failed";

thread_local! {
    /// The last panic of this thread: where it was, and its message.
    static PANIC: RefCell<Option<(String, String)>> = const { RefCell::new(None) };
}

/// One test, from its start to its end. When it is dropped, its result goes
/// into the report.
pub struct Case {
    name: String,
    /// The test file, without `.rs`.
    file: String,
    folder: PathBuf,
    /// The screen when it failed.
    screen: String,
}

impl Case {
    /// `name` is the name of the test function.
    #[must_use]
    #[track_caller]
    pub fn new(name: &str) -> Self {
        static HOOK: Once = Once::new();
        HOOK.call_once(|| {
            let before = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |info| {
                remember(info);
                before(info);
            }));
        });
        let program = std::env::current_exe().unwrap_or_default();
        let program = program.file_stem().unwrap_or_default().to_string_lossy();
        // Cargo names it `<test file>-<hash>`.
        let file = program.rsplit_once('-').map_or(&*program, |(file, _)| file);
        assert!(
            function(&source(file), name).is_some(),
            "tests/{file}.rs has no test `{name}`: the report needs its name"
        );
        Self {
            name: name.into(),
            file: file.into(),
            folder: Path::new(env!("CARGO_MANIFEST_DIR")).join("report"),
            screen: String::new(),
        }
    }

    pub(crate) fn report_to(&mut self, folder: PathBuf) {
        self.folder = folder;
    }

    /// What there is to see of a failure. The GIF is copied.
    pub(crate) fn failed_with(&mut self, screen: &str, gif: Option<&Path>) {
        self.screen = screen.trim_end().into();
        let _ = fs::create_dir_all(&self.folder);
        let kept = self.folder.join(format!("{}.gif", self.name));
        let _ = fs::remove_file(&kept);
        if let Some(gif) = gif {
            let _ = fs::copy(gif, kept);
        }
    }

    fn write(&self) -> std::io::Result<()> {
        let parts = self.folder.join("parts");
        fs::create_dir_all(&parts)?;
        // Tests run side by side, and so may test files.
        let lock = fs::File::create(parts.join(".lock"))?;
        lock.lock()?;
        let gif = format!("{}.gif", self.name);
        let time = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        let mut part = String::new();
        if std::thread::panicking() {
            // Of two programs in one test only the first dropped, the one in
            // use, has the panic.
            let Some((place, message)) = PANIC.take() else {
                return Ok(());
            };
            let _ = writeln!(part, "{FAILED} {time} {}", self.file);
            let headings: Vec<String> = SCENARIOS
                .iter()
                .filter(|(.., scenario)| *scenario == self.name)
                .map(|(heading, ..)| format!("*{heading}*"))
                .collect();
            if !headings.is_empty() {
                let _ = write!(part, "Manual: {} · ", headings.join(", "));
            }
            let _ = writeln!(part, "`{place}` · {time}\n");
            // The harness puts the screen after an empty line. It is folded:
            // the GIF shows it too.
            let (what, screen) = message.split_once("\n\n").unwrap_or((&message, ""));
            let screen = if screen.is_empty() {
                &self.screen
            } else {
                screen
            };
            let _ = writeln!(part, "````text\n{}\n````\n", what.trim_end());
            if self.folder.join(&gif).exists() {
                let _ = writeln!(part, "![{}]({gif})\n", self.name);
            }
            if !screen.is_empty() {
                let _ = writeln!(
                    part,
                    "<details><summary>The last screen, as text</summary>\n\n\
                     ````text\n{}\n````\n\n</details>\n",
                    screen.trim_end()
                );
            }
        } else {
            let _ = writeln!(part, "{PASSED} {time} {}", self.file);
            let _ = fs::remove_file(self.folder.join(gif));
        }
        fs::write(parts.join(format!("{}.md", self.name)), part)?;
        put_together(&self.folder)
    }
}

impl Drop for Case {
    fn drop(&mut self) {
        // A report that can't be written must not change a test's result.
        if let Err(error) = self.write() {
            eprintln!("no report of {}: {error}", self.name);
        }
    }
}

fn remember(info: &PanicHookInfo) {
    let payload = info.payload();
    let message = payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied())
        .unwrap_or("(no message)");
    let place = info
        .location()
        .map_or_else(String::new, |at| format!("{}:{}", at.file(), at.line()));
    PANIC.set(Some((place, message.into())));
}

/// The text of a test file.
fn source(file: &str) -> String {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    fs::read_to_string(tests.join(format!("{file}.rs"))).unwrap_or_default()
}

/// Where the test `name` starts in the text of its file.
fn function(source: &str, name: &str) -> Option<usize> {
    source.find(&format!("\nfn {name}()"))
}

/// Why the test is not run by default, from its `#[ignore = "…"]`: the
/// program doesn't do yet what the test asks for.
fn known_fault(source: &str, name: &str) -> Option<String> {
    let before = &source[..function(source, name)?];
    let mut attributes = before
        .lines()
        .rev()
        .take_while(|line| line.starts_with("#["));
    let reason = attributes.find_map(|line| line.strip_prefix("#[ignore = \""))?;
    Some(reason.trim_end_matches("\"]").replace("\\\"", "\""))
}

/// Writes `report.md` from the parts.
fn put_together(folder: &Path) -> std::io::Result<()> {
    let mut parts: Vec<PathBuf> = fs::read_dir(folder.join("parts"))?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|kind| kind == "md"))
        .collect();
    parts.sort();

    let (mut failures, mut faults) = (String::new(), String::new());
    let (mut failed, mut known, mut passed) = (0, 0, Vec::new());
    let mut newest = String::new();
    for path in parts {
        let text = fs::read_to_string(&path)?;
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        let (head, body) = text.split_once('\n').unwrap_or((&text, ""));
        let mut head = head.splitn(4, ' ');
        let mut word = || head.next().unwrap_or_default();
        let (result, day, time, file) = (word(), word(), word(), word());
        let source = source(file);
        if function(&source, &name).is_none() {
            // The test was renamed or removed.
            fs::remove_file(&path)?;
            let _ = fs::remove_file(folder.join(format!("{name}.gif")));
            continue;
        }
        newest = newest.max(format!("{day} {time}"));
        match (known_fault(&source, &name), result) {
            (Some(why), FAILED) => {
                known += 1;
                let _ = writeln!(faults, "### {name}\n{why}\n\n{body}");
            }
            (Some(_), _) => {
                known += 1;
                let _ = writeln!(faults, "### {name}\nPasses now: remove its `#[ignore]`.\n");
            }
            (None, FAILED) => {
                failed += 1;
                let _ = writeln!(failures, "### {name}\n{body}");
            }
            (None, _) => passed.push(name.into_owned()),
        }
    }

    let mut report = format!(
        "<!-- AI agents: don't open the GIFs unless you are asked to. The message, the line \
         and the last screen are here as text. -->\n\n# End-to-end tests\n\n{newest} · **{failed} failed** · {} passed · {known} known faults\n\n\
         Each test is shown as its last run left it.\n\n",
        passed.len()
    );
    if failed > 0 {
        let _ = writeln!(report, "## Failed\n\n{failures}");
    }
    if known > 0 {
        let _ = writeln!(
            report,
            "## Known faults\n\nThe manual says it, the program doesn't do it yet. \
             These tests run only with `-- --ignored`.\n\n{faults}"
        );
    }
    if !passed.is_empty() {
        let _ = writeln!(report, "## Passed\n\n{}", passed.join(" · "));
    }
    fs::write(folder.join("report.md"), report)
}
