//! Keeps the rule map in `docs/architecture.md` ("Where rules live") true.
//!
//! The map says, for each rule, where it is decided, where else it is
//! written, which tests pin it and which doc headings state it. This test
//! fails when a name in the map no longer exists, or when a source file, a
//! public item of the library crates or a doc heading is in no row.
//!
//! It can't check that the places in a row agree: that takes reading the row.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

/// How many entries "Also written in" may hold, over all rows. Each entry is
/// a rule written a second time. This number only goes down: merge a copy
/// into its owner, then lower it. A new copy that must stay takes the place
/// of another one.
const MAX_COPIES: usize = 48;

const SECTION: &str = "## Where rules live";
/// The words that say what kind of copy an "Also written in" entry is.
const COPY_KINDS: [&str; 4] = ["early", "mirror", "sql", "debt"];
/// The crates whose every public item must be in the map.
const LIBRARIES: [&str; 4] = ["lv-core", "lv-store", "lv-import", "lv-edn"];
const ITEM_KINDS: [&str; 8] = [
    "fn", "struct", "enum", "const", "static", "type", "trait", "mod",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    fs::read_to_string(root().join(path)).unwrap_or_default()
}

/// Every `.rs` file under `dir`, as a path from the repository root.
fn rust_files(dir: &str, found: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(root().join(dir)) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = format!("{dir}/{name}");
        if entry.path().is_dir() {
            rust_files(&path, found);
        } else if Path::new(&name).extension().is_some_and(|ext| ext == "rs") {
            found.push(path);
        }
    }
}

fn crates() -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(root().join("crates"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Whether `text` defines `item`: a line such as `fn item(` or `struct item {`.
fn defines(text: &str, item: &str) -> bool {
    ITEM_KINDS.iter().any(|kind| {
        let start = format!("{kind} {item}");
        text.match_indices(&start).any(|(at, _)| {
            let before = text[..at].chars().next_back();
            let after = text[at + start.len()..].chars().next();
            !before.is_some_and(is_name_char) && !after.is_some_and(is_name_char)
        })
    })
}

/// The public items a source file defines outside its tests.
fn public_items(text: &str) -> Vec<String> {
    let mut items = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        // Tests come last in every file.
        if line == "#[cfg(test)]" {
            break;
        }
        let Some(rest) = line.strip_prefix("pub ") else {
            continue;
        };
        // `pub const fn` is a function.
        let rest = rest
            .strip_prefix("const fn ")
            .map_or_else(|| rest.to_string(), |name| format!("fn {name}"));
        let Some((kind, rest)) = rest.split_once(' ') else {
            continue;
        };
        if ITEM_KINDS.contains(&kind) && kind != "mod" {
            let name: String = rest.chars().take_while(|c| is_name_char(*c)).collect();
            if !name.is_empty() {
                items.push(name);
            }
        }
    }
    items
}

/// The `##` to `####` headings of a doc, without backticks.
fn headings(doc: &str) -> BTreeSet<String> {
    let mut in_code = false;
    let mut found = BTreeSet::new();
    for line in read(doc).lines() {
        if line.starts_with("```") {
            in_code = !in_code;
        }
        let marks = line.chars().take_while(|c| *c == '#').count();
        if !in_code && (2..=4).contains(&marks) && line[marks..].starts_with(' ') {
            found.insert(line[marks..].replace('`', "").trim().to_string());
        }
    }
    found
}

/// The texts in backticks in a table cell, each with what follows it up to
/// the next one.
fn references(cell: &str) -> Vec<(&str, &str)> {
    let parts: Vec<&str> = cell.split('`').collect();
    parts
        .chunks(2)
        .skip(1)
        .zip(parts.iter().skip(1).step_by(2))
        .map(|(after, reference)| (*reference, after[0]))
        .collect()
}

struct Row {
    rule: String,
    decided: String,
    copies: String,
    tests: String,
    docs: String,
}

/// The rows of the map, and the lines that are not five cells.
fn rows(problems: &mut Vec<String>) -> Vec<Row> {
    let text = read("docs/architecture.md");
    let Some(start) = text.find(SECTION) else {
        problems.push(format!("docs/architecture.md has no section \"{SECTION}\""));
        return Vec::new();
    };
    let section = &text[start + SECTION.len()..];
    let section = section.find("\n## ").map_or(section, |end| &section[..end]);
    let mut found = Vec::new();
    // The first two table lines are the column names and the ruler.
    for line in section.lines().filter(|l| l.starts_with('|')).skip(2) {
        let cells: Vec<&str> = line.trim().trim_matches('|').split('|').collect();
        if let [rule, decided, copies, tests, docs] = cells[..] {
            found.push(Row {
                rule: rule.trim().to_string(),
                decided: decided.trim().to_string(),
                copies: copies.trim().to_string(),
                tests: tests.trim().to_string(),
                docs: docs.trim().to_string(),
            });
        } else {
            problems.push(format!(
                "this row of the map does not have five cells: {line}"
            ));
        }
    }
    found
}

/// Checks that a `path::item` or `path` reference names something real.
fn resolve(reference: &str, rule: &str, problems: &mut Vec<String>) {
    let (path, item) = reference
        .split_once("::")
        .map_or((reference, None), |(path, item)| (path, Some(item)));
    if !root().join(path).is_file() {
        problems.push(format!(
            "row \"{rule}\": no file {path}. Fix the path, or remove it from the row"
        ));
    } else if let Some(item) = item.filter(|item| !defines(&read(path), item)) {
        problems.push(format!(
            "row \"{rule}\": {path} does not define `{item}`. It was renamed or removed: \
             update the row, and check the rest of the row still holds"
        ));
    }
}

/// What the rows of the map name.
#[derive(Default)]
struct Named {
    /// Every code reference, as written.
    code: BTreeSet<String>,
    /// Every doc heading: the doc and the heading.
    headings: BTreeSet<(&'static str, String)>,
}

/// Checks each row by itself: its shape, and that what it names exists.
fn check_rows(rows: &[Row], problems: &mut Vec<String>) -> Named {
    let mut rules = BTreeSet::new();
    let mut owners = BTreeSet::new();
    let mut named = Named::default();
    let mut copies = 0;
    for row in rows {
        let rule = row.rule.as_str();
        if !rules.insert(rule) {
            problems.push(format!("two rows of the map have the rule \"{rule}\""));
        }
        // Where it is decided: the first reference is the owner.
        let decided = references(&row.decided);
        match decided.first() {
            Some((owner, _)) if !owners.insert(*owner) => problems.push(format!(
                "row \"{rule}\": `{owner}` already decides another row. One owner, one row"
            )),
            Some(_) => {}
            None => problems.push(format!("row \"{rule}\": \"Decided in\" names no code")),
        }
        // Where else it is written: each with the kind of copy it is.
        let written = references(&row.copies);
        if written.is_empty() && row.copies != "none" {
            problems.push(format!(
                "row \"{rule}\": \"Also written in\" must be `none` or references"
            ));
        }
        for (reference, after) in &written {
            copies += 1;
            let kind = after.trim_start().strip_prefix('(');
            let kind = kind
                .and_then(|rest| rest.split_once(')'))
                .map(|(kind, _)| kind);
            if !kind.is_some_and(|kind| COPY_KINDS.contains(&kind)) {
                problems.push(format!(
                    "row \"{rule}\": `{reference}` needs one of (early) (mirror) (sql) (debt) after it"
                ));
            }
        }
        let tests = references(&row.tests);
        if tests.is_empty() && row.tests != "none" {
            problems.push(format!("row \"{rule}\": \"Tests\" must be `none` or tests"));
        }
        for (reference, _) in decided.iter().chain(&written).chain(&tests) {
            resolve(reference, rule, problems);
            named.code.insert((*reference).to_string());
        }
        // Which doc headings state it.
        for entry in row.docs.split(';').map(str::trim) {
            let heading = [
                ("concepts: ", "docs/concepts.md"),
                ("manual: ", "docs/manual.md"),
            ]
            .into_iter()
            .find_map(|(prefix, doc)| Some((doc, entry.strip_prefix(prefix)?.trim())));
            match heading {
                Some((doc, heading)) if headings(doc).contains(heading) => {
                    named.headings.insert((doc, heading.to_string()));
                }
                Some((doc, heading)) => problems.push(format!(
                    "row \"{rule}\": {doc} has no heading \"{heading}\". It was renamed or \
                     removed: update the row"
                )),
                None if entry == "none" => {}
                None => problems.push(format!(
                    "row \"{rule}\": \"Docs\" entry \"{entry}\" must be `none`, \
                     `concepts: heading` or `manual: heading`"
                )),
            }
        }
    }
    if copies > MAX_COPIES {
        problems.push(format!(
            "the map lists {copies} copies of rules, more than MAX_COPIES ({MAX_COPIES}). \
             Call the owner instead of writing the rule again. If the new copy must stay, \
             remove another copy in the same change, or ask. MAX_COPIES is never raised \
             to make this pass"
        ));
    }
    named
}

/// Checks that nothing is outside the map: source files, public items of
/// the library crates, doc headings.
fn check_coverage(named: &Named, problems: &mut Vec<String>) {
    let paths: BTreeSet<&str> = named
        .code
        .iter()
        .map(|reference| {
            reference
                .split_once("::")
                .map_or(reference.as_str(), |r| r.0)
        })
        .collect();
    for name in crates() {
        let mut files = Vec::new();
        rust_files(&format!("crates/{name}/src"), &mut files);
        for file in files {
            if !paths.contains(file.as_str()) {
                problems.push(format!(
                    "{file} is in no row of the map. Add it to the row of the rule it serves"
                ));
            }
            for item in public_items(&read(&file)) {
                let reference = format!("{file}::{item}");
                if LIBRARIES.contains(&name.as_str()) && !named.code.contains(&reference) {
                    problems.push(format!(
                        "`{reference}` is public and in no row of the map. Add it to \
                         \"Decided in\" of the rule it is part of, or start a row"
                    ));
                }
            }
        }
    }
    for doc in ["docs/concepts.md", "docs/manual.md"] {
        for heading in headings(doc) {
            if !named.headings.contains(&(doc, heading.clone())) {
                problems.push(format!(
                    "the heading \"{heading}\" of {doc} is in no row of the map. Add it to \
                     \"Docs\" of the rule it states"
                ));
            }
        }
    }
}

/// The short architecture page names every crate and every part of the app.
fn check_architecture(problems: &mut Vec<String>) {
    let architecture = read("docs/architecture.md");
    let app = read("crates/log-vault/src/lib.rs");
    let modules = app
        .lines()
        .filter_map(|line| line.strip_prefix("pub mod ")?.strip_suffix(';'));
    for name in crates().iter().map(String::as_str).chain(modules) {
        if !architecture.contains(name) {
            problems.push(format!("docs/architecture.md does not mention `{name}`"));
        }
    }
}

/// Code and lasting docs say where a rule is stated by its heading in the
/// lasting docs. The development log is temporary and is never cited.
fn check_citations(problems: &mut Vec<String>) {
    let cited = [
        ["docs/", "specs"].concat(),
        ["the ", "spec"].concat(),
        ["data ", "rule"].concat(),
    ];
    let mut sources = vec![
        "docs/concepts.md".to_string(),
        "docs/manual.md".to_string(),
        "docs/architecture.md".to_string(),
    ];
    rust_files("crates", &mut sources);
    for path in sources.iter().filter(|path| !path.contains("/target/")) {
        for (number, line) in read(path).lines().enumerate() {
            let lower = line.to_lowercase();
            if cited.iter().any(|text| lower.contains(text.as_str())) {
                problems.push(format!(
                    "{path}:{} cites the development log. Name the heading in \
                     docs/concepts.md or docs/manual.md instead",
                    number + 1
                ));
            }
        }
    }
}

#[test]
fn the_rule_map_matches_the_code() {
    let mut problems = Vec::new();
    let rows = rows(&mut problems);
    let named = check_rows(&rows, &mut problems);
    check_coverage(&named, &mut problems);
    check_architecture(&mut problems);
    check_citations(&mut problems);

    let mut report = String::new();
    for problem in &problems {
        writeln!(report, "- {problem}").ok();
    }
    assert!(
        problems.is_empty(),
        "the rule map and the code disagree ({}):\n{report}",
        problems.len()
    );
}
