use lv_edn::{Name, Value, parse};
use proptest::prelude::*;

fn read(text: &str) -> Value {
    parse(text).unwrap_or_else(|e| panic!("{text:?}: {e}"))
}

fn fails(text: &str) -> String {
    parse(text).expect_err(text).to_string()
}

fn key(name: &str) -> Value {
    let (ns, name) = match name.split_once('/') {
        Some((ns, name)) => (Some(ns), name),
        None => (None, name),
    };
    Value::Keyword(Name::new(ns, name))
}

fn big(text: &str) -> Value {
    Value::BigNum(text.into())
}

#[test]
fn atoms() {
    let all = read("[nil true false 0 -17 +5 1.5 -2e3 ##Inf 12N 1.5M 1/2 9223372036854775808]");
    assert_eq!(
        all.items().unwrap(),
        [
            Value::Nil,
            Value::Bool(true),
            Value::Bool(false),
            Value::Int(0),
            Value::Int(-17),
            Value::Int(5),
            Value::Float(1.5),
            Value::Float(-2000.0),
            Value::Float(f64::INFINITY),
            big("12N"),
            big("1.5M"),
            big("1/2"),
            big("9223372036854775808"),
        ]
    );
    assert_eq!(read("[##-Inf ##NaN]").to_string(), "[##-Inf ##NaN]");
    assert_eq!(Value::Float(1.0).to_string(), "1.0");
    assert_eq!(read("1796570475543"), Value::Int(1_796_570_475_543));
}

#[test]
fn strings_and_chars() {
    assert_eq!(
        read(r#""a\"b\\c\n\t\r\b\f\u00e9""#),
        Value::Str("a\"b\\c\n\t\r\u{8}\u{c}é".into())
    );
    assert_eq!(
        read("\"one\ntwo ; not a comment\""),
        Value::Str("one\ntwo ; not a comment".into())
    );
    assert_eq!(read(r#""\ud83d\ude00""#), Value::Str("😀".into()));
    assert_eq!(read(r#""\ud83d!""#), Value::Str("\u{fffd}!".into()));
    assert!(fails(r#""\q""#).contains("unknown escape"));
    assert!(fails("\"open").contains("unexpected end"));

    let chars = read(r"[\a \newline \space \tab \return \formfeed \backspace \u00e9 \( \,]");
    let expected = ['a', '\n', ' ', '\t', '\r', '\u{c}', '\u{8}', 'é', '(', ','];
    assert_eq!(chars.items().unwrap(), expected.map(Value::Char));
    assert!(fails(r"\nope").contains("unknown character"));
}

#[test]
fn symbols_and_keywords() {
    let sym = |ns, name| Value::Symbol(Name::new(ns, name));
    assert_eq!(
        read("[foo ns/foo / :foo :ns/foo -]").items().unwrap(),
        [
            sym(None, "foo"),
            sym(Some("ns"), "foo"),
            sym(None, "/"),
            key("foo"),
            key("ns/foo"),
            sym(None, "-")
        ]
    );
    assert!(fails("::foo").contains("bad keyword"));
    assert!(fails(":a/").contains("bad keyword"));
    assert!(fails("a/b/c").contains("bad symbol"));
    assert!(fails("012").contains("bad number"));
    assert!(fails("1.2.3").contains("bad number"));
}

#[test]
fn collections() {
    assert_eq!(
        read("[[] ({}) #{}]"),
        Value::Vector(vec![
            Value::Vector(vec![]),
            Value::List(vec![Value::Map(vec![])]),
            Value::Set(vec![]),
        ])
    );
    assert_eq!(read("[1,2,3]"), read("[1 2 3]"));
    assert_eq!(read("{:a 1 :b/c [2]}").get("b/c"), Some(&read("[2]")));
    assert_eq!(read("{:a 1}").get("b"), None);
    assert!(fails("{:a 1 :b}").contains("odd number"));
    assert!(fails("{:a 1 :a 2}").contains("duplicate key"));
    assert!(fails("#{1 2 1}").contains("duplicate value"));
}

#[test]
fn tags_and_reader_extras() {
    let tagged =
        |tag, value: &str| Value::Tagged(Name::new(None, tag), Box::new(Value::Str(value.into())));
    assert_eq!(read("#uuid \"x\""), tagged("uuid", "x"));
    let inst = "2026-12-06T15:21:15.178-00:00";
    assert_eq!(read(&format!("#inst \"{inst}\"")), tagged("inst", inst));
    assert_eq!(
        read("#foo/bar [1]"),
        Value::Tagged(Name::new(Some("foo"), "bar"), Box::new(read("[1]")))
    );
    assert_eq!(
        read("#:block{:content \"a\" :_/x 1 :other/y 2}"),
        read("{:block/content \"a\" :x 1 :other/y 2}")
    );
    assert_eq!(read("#_ 1 2"), Value::Int(2));
    assert_eq!(read("[1 #_ #_ 2 3 4] ; done"), read("[1 4]"));
    assert_eq!(read("\u{feff}1"), Value::Int(1));
}

#[test]
fn errors_say_where() {
    assert_eq!(fails("[1\n 2 )"), "line 2, column 4: unexpected `)`");
    assert_eq!(fails("é ]"), "line 1, column 3: unexpected `]`");
    assert_eq!(fails("1 2"), "line 1, column 3: more than one value");
    assert_eq!(fails("1 [2]"), "line 1, column 3: more than one value");
    for unfinished in [
        "",
        " ; nothing",
        "[1",
        "(",
        "{:a",
        "#{",
        "#",
        "#uuid",
        "#_",
        "\\",
    ] {
        assert!(fails(unfinished).contains("unexpected end"), "{unfinished}");
    }
}

#[test]
fn deep_nesting_is_an_error_not_a_crash() {
    assert!(fails(&"[".repeat(100_000)).contains("nested deeper"));
    assert!(fails(&"#a ".repeat(100_000)).contains("nested deeper"));
    let deep = format!("{}{}", "[".repeat(1024), "]".repeat(1024));
    assert_eq!(read(&deep).to_string(), deep);
}

#[test]
fn the_samples_parse() {
    let sample = read(include_str!("sample.edn"));
    assert_eq!(sample.get("version"), Some(&Value::Int(1)));
    assert_eq!(
        sample
            .get("blocks")
            .and_then(Value::items)
            .map(<[Value]>::len),
        Some(2)
    );
    read(include_str!("file-graph.edn"));
    let db = read(include_str!("db-human.edn"));
    assert_eq!(
        db.get("logseq.db.sqlite.export/export-type"),
        Some(&key("graph-human"))
    );
}

fn name() -> impl Strategy<Value = Name> {
    let part = "[a-z][a-z0-9.*+!?_-]{0,5}";
    (proptest::option::of(part), part)
        .prop_filter("reserved words", |(ns, name)| {
            ns.is_some() || !["nil", "true", "false"].contains(&name.as_str())
        })
        .prop_map(|(ns, name)| Name { ns, name })
}

fn unique(mut items: Vec<Value>) -> Vec<Value> {
    let mut seen = std::collections::HashSet::new();
    items.retain(|item| seen.insert(item.clone()));
    items
}

fn value() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        Just(Value::Nil),
        any::<bool>().prop_map(Value::Bool),
        any::<i64>().prop_map(Value::Int),
        any::<f64>().prop_map(|x| Value::Float(if x.is_nan() { f64::NAN } else { x })),
        "[1-9][0-9]{0,3}N|[0-9]\\.[0-9]M|[1-9]/[1-9]|92233720368547758[0-9]{3}"
            .prop_map(Value::BigNum),
        any::<String>().prop_map(Value::Str),
        any::<char>().prop_map(Value::Char),
        name().prop_map(Value::Symbol),
        name().prop_map(Value::Keyword),
    ];
    leaf.prop_recursive(4, 32, 4, |inner| {
        let items = proptest::collection::vec(inner.clone(), 0..4);
        prop_oneof![
            items.clone().prop_map(Value::List),
            items.clone().prop_map(Value::Vector),
            items.clone().prop_map(|items| Value::Set(unique(items))),
            (items.clone(), items).prop_map(|(keys, values)| {
                Value::Map(unique(keys).into_iter().zip(values).collect())
            }),
            (name(), inner).prop_map(|(tag, value)| Value::Tagged(tag, Box::new(value))),
        ]
    })
}

proptest! {
    #[test]
    fn any_text_parses_or_fails_cleanly(text in "\\PC{0,40}", edn in "[\\[\\](){}#:\"\\\\_; \n0-9a-z/.+-]{0,40}") {
        let _ = parse(&text);
        let _ = parse(&edn);
    }

    #[test]
    fn printing_reads_back(value in value()) {
        prop_assert_eq!(parse(&value.to_string()), Ok(value));
    }
}
