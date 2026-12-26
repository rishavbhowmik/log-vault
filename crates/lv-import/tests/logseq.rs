use lv_core::{Uuid, block_refs, is_valid_name, parse, render, stored_form};
use lv_edn::{Name, Value};
use lv_import::logseq::read;
use lv_import::{ImportError, Imported};
use proptest::prelude::*;

/// Each page as (name, text).
fn pages(imported: &Imported) -> Vec<(&str, String)> {
    imported
        .pages
        .iter()
        .map(|p| (p.name.as_str(), render(&p.blocks)))
        .collect()
}

/// An export of pages, each a name and its top-level blocks' contents.
fn export(pages: &[(&str, &[&str])]) -> String {
    let text = |text: &str| Value::Str(text.into());
    let pages = pages.iter().map(|(name, blocks)| {
        let blocks = blocks
            .iter()
            .map(|content| Value::Map(vec![(keyword("content"), text(content))]));
        Value::Map(vec![
            (keyword("page-name"), text(name)),
            (keyword("children"), Value::Vector(blocks.collect())),
        ])
    });
    Value::Map(vec![
        (Value::Keyword(Name::new(None, "version")), Value::Int(1)),
        (
            Value::Keyword(Name::new(None, "blocks")),
            Value::List(pages.collect()),
        ),
    ])
    .to_string()
}

fn import(pages_in: &[(&str, &[&str])]) -> Vec<(String, String)> {
    let imported = read(&export(pages_in)).unwrap();
    pages(&imported)
        .into_iter()
        .map(|(name, text)| (name.to_string(), text))
        .collect()
}

fn page(name: &str, text: &str) -> (String, String) {
    (name.to_string(), text.to_string())
}

#[test]
fn the_real_export() {
    let imported = read(include_str!("../../lv-edn/tests/sample.edn")).unwrap();
    assert_eq!(
        pages(&imported),
        [
            // Logseq's built-in page had only an empty block.
            ("Contents", String::new()),
            (
                "2026-12-06",
                "- abcded g\n- [[p1]] page 1\n- [[p2]] page 2\n- [[2026-12-05]] was yesterday"
                    .into()
            ),
        ]
    );
    assert_eq!(imported.skipped, 0);
}

/// A real export with a block reference: the block it points at is there,
/// under the id Logseq gave it.
#[test]
fn blocks_keep_the_ids_of_the_export() {
    let export = include_str!("../../lv-edn/tests/inter-block-links.edn");
    let imported = read(export).unwrap();
    let blocks = |page: &str| {
        let found = imported.pages.iter().find(|p| p.name == page);
        &found.unwrap().blocks
    };
    let refs = block_refs(&blocks("2026-12-25")[0].content);
    let target = blocks("2026-12-06")
        .iter()
        .find(|b| b.id == Some(refs[0].id));
    assert_eq!(target.unwrap().content, "[[p2]] page 2");

    // Two blocks with one id: the first keeps it. An id that can't be read is
    // none. A block that splits keeps it on its first part.
    let id = "6b15846e-7042-4fae-a3b3-ab01d6725f89";
    let block = |id: &str, text: &str| format!("{{:block/id {id} :block/content {text:?}}}");
    let tagged = format!("#uuid \"{id}\"");
    let page = |name: &str, blocks: &[String]| {
        format!(
            "{{:block/page-name {name:?} :block/children [{}]}}",
            blocks.join(" ")
        )
    };
    let export = format!(
        "{{:version 1 :blocks [{} {}]}}",
        page(
            "A",
            &[block("#uuid \"x\"", "bad"), block(&tagged, "one\n- two")]
        ),
        page("B", &[block(&tagged, "again"), block("nil", "none")]),
    );
    let ids: Vec<Vec<Option<Uuid>>> = read(&export)
        .unwrap()
        .pages
        .iter()
        .map(|p| p.blocks.iter().map(|b| b.id).collect())
        .collect();
    let kept = Uuid::try_parse(id).ok();
    assert_eq!(ids, [vec![None, kept, None], vec![None, None]]);
}

#[test]
fn properties_nesting_and_logseq_markup() {
    let imported = read(include_str!("../../lv-edn/tests/file-graph.edn")).unwrap();
    let text = "\
- tags:: [[notes]]
- TODO Read #rust [label]([[Page]]) ((99999999-9999-4999-8999-999999999999))
  SCHEDULED: <2026-12-06 Sun>
  owner:: [[Rishav]]
  - Child
- Next sibling";
    assert_eq!(pages(&imported), [("Demo", text.to_string())]);
}

#[test]
fn loose_shapes_are_read() {
    // Lists and vectors mixed; properties nil, {} or missing; children
    // missing; content missing; unknown keys; Logseq's own properties.
    let imported = read(
        r#"{:version 1 :extra true :blocks
            [{:block/page-name "A" :block/properties nil :block/format :markdown
              :block/children ({:block/content "one" :block/properties {}
                                :block/children [{:block/content "two\r\nlines"}]}
                               {:block/children ({:block/content "under nothing"})}
                               {:block/content "three"
                                :block/properties {:id "x" :collapsed true :n 3 :who ["B" "c]d" "x\ny]" :k] "s" "t"}})}
             {:block/page-name "Empty"}
             {:block/children [{:block/content "nameless"}]}]}"#,
    )
    .unwrap();
    // A property's page names are repaired like page names: `c]d` is
    // allowed and stays; `x⏎y]` is not, and becomes `x y)`.
    let text = "- one\n  - two\n    lines\n- \n  - under nothing\n- three\n  n:: 3\n  who:: [[B]], [[c]d]], [[x y)]], :k\n  s:: t";
    assert_eq!(
        pages(&imported),
        [("A", text.to_string()), ("Empty", String::new())]
    );
    assert_eq!(imported.skipped, 1);
}

#[test]
fn the_first_spelling_wins() {
    assert_eq!(
        import(&[
            ("Day", &["[[rust]] and `[[RUST]]`"]),
            ("Rust", &["about [[RUST]], #Rust, #[[RUST]]"]),
            ("notes", &["a"]),
            ("Notes", &["b [[NOTES]]"]),
        ]),
        [
            page("Day", "- [[rust]] and `[[RUST]]`"),
            // Tags follow too, each in its own form.
            page("rust", "- about [[rust]], #rust, #[[rust]]"),
            // Two pages that are one in Logseq become one, in file order.
            page("notes", "- a\n- b [[notes]]"),
        ]
    );
}

#[test]
fn task_words_are_kept_and_now_is_doing() {
    // `[[todo]]` is met first; the plain words are still written in capitals.
    assert_eq!(
        import(&[(
            "A",
            &[
                "[[todo]]",
                "TODO x",
                "NOW y",
                "NOWHERE",
                "in NOW",
                "WAITING z"
            ]
        )]),
        [page(
            "A",
            "- [[todo]]\n- TODO x\n- DOING y\n- NOWHERE\n- in NOW\n- WAITING z"
        )]
    );
    assert_eq!(lv_core::state_of("DOING y"), Some("DOING"));
}

#[test]
fn journals_become_dates() {
    assert_eq!(
        import(&[
            (
                "Dec 6th, 2026",
                &["see [[dec 5th, 2026]] and [[Dec 6th]] #[[Dec 4th, 2026]]"],
            ),
            ("Dec 6th", &["no year, so not a journal"]),
            ("2026-12-06", &["already a date: same day"]),
            ("06-12-2026", &["another format: stays a page"]),
        ]),
        [
            page(
                "2026-12-06",
                "- see [[2026-12-05]] and [[Dec 6th]] #[[2026-12-04]]\n- already a date: same day"
            ),
            page("Dec 6th", "- no year, so not a journal"),
            page("06-12-2026", "- another format: stays a page"),
        ]
    );
    // 13 can't be a month, so both names are day-month-year.
    let names: Vec<String> = import(&[("03-04-2026", &["a"]), ("13-04-2026", &["b"])])
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(names, ["2026-04-03", "2026-04-13"]);
}

#[test]
fn names_are_made_storable() {
    assert_eq!(
        import(&[
            ("a[b]", &["x"]),
            ("c]d", &["w"]),
            ("", &["y [[Untitled]]"]),
            (" ", &["z"])
        ]),
        [
            page("a(b)", "- x"),
            // A name that is allowed stays as written.
            page("c]d", "- w"),
            page("Untitled (2)", "- y [[Untitled]]"),
            page("Untitled (3)", "- z"),
        ]
    );
}

#[test]
fn text_is_stored_as_the_editor_would_store_it() {
    // In the editor's text format, that second line is a child block.
    let imported = import(&[("P", &["first\n- not a bullet in Logseq", "", "last"])]);
    assert_eq!(
        imported,
        [page("P", "- first\n  - not a bullet in Logseq\n- last")]
    );
}

#[test]
fn other_files_are_refused() {
    let refused = |text: &str| read(text).unwrap_err();
    assert_eq!(refused("{:datoms []}"), ImportError::DbGraph);
    assert_eq!(
        refused(include_str!("../../lv-edn/tests/db-human.edn")),
        ImportError::DbGraph
    );
    assert_eq!(refused("{:version 2 :blocks []}"), ImportError::NotLogseq);
    assert_eq!(refused("{:version 1}"), ImportError::NotLogseq);
    assert_eq!(refused("[1 2]"), ImportError::NotLogseq);
    assert_eq!(
        refused("{:version 1\n :blocks (").to_string(),
        "Not EDN: line 2, column 11: unexpected end of input"
    );
    assert!(ImportError::DbGraph.to_string().contains("DB-graph export"));
}

fn keyword(name: &str) -> Value {
    Value::Keyword(Name::new(Some("block"), name))
}

/// A random block tree as Logseq would export it.
fn blocks() -> impl Strategy<Value = Value> {
    let name = "(Rust|rust|RUST|Dec 6th, 2026|dec 6th, 2026|2026-12-06|a\\[b\\]| )";
    let content = format!("(\\[\\[{name}\\]\\]|`|\n|- |x| |```){{0,6}}");
    let leaf = proptest::string::string_regex(&content)
        .unwrap()
        .prop_map(|content| Value::Map(vec![(keyword("content"), Value::Str(content))]));
    leaf.prop_recursive(3, 12, 3, |inner| {
        (proptest::collection::vec(inner, 0..3), "[a-z ]{0,3}").prop_map(|(children, content)| {
            Value::Map(vec![
                (keyword("content"), Value::Str(content)),
                (keyword("children"), Value::Vector(children)),
            ])
        })
    })
}

proptest! {
    #[test]
    fn any_export_gives_valid_unique_pages(
        pages in proptest::collection::vec(
            ("(Rust|rust|Dec 6th, 2026|2026-12-06|a\\[b\\]| |)", proptest::collection::vec(blocks(), 0..3)),
            0..5,
        )
    ) {
        let pages = pages.into_iter().map(|(name, blocks)| Value::Map(vec![
            (keyword("page-name"), Value::Str(name)),
            (keyword("children"), Value::List(blocks)),
        ])).collect();
        let root = Value::Map(vec![
            (Value::Keyword(Name::new(None, "version")), Value::Int(1)),
            (Value::Keyword(Name::new(None, "blocks")), Value::List(pages)),
        ]);
        let imported = read(&root.to_string()).unwrap();
        let mut names = std::collections::HashSet::new();
        for page in &imported.pages {
            prop_assert!(is_valid_name(&page.name), "{:?}", page.name);
            prop_assert!(names.insert(lv_core::name_key(&page.name)), "{:?} twice", page.name);
            prop_assert_eq!(&stored_form(&page.blocks), &page.blocks);
            // No ids in these exports: none are made up here.
            prop_assert_eq!(&parse(&render(&page.blocks)), &page.blocks);
        }
    }
}
