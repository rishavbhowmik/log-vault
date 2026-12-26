//! Every heading of the manual has a scenario.

use std::path::Path;

use lv_e2e::manual::SCENARIOS;
use lv_e2e::report::Case;

#[test]
fn the_manual_is_covered() {
    let _case = Case::new("the_manual_is_covered");
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let manual = std::fs::read_to_string(here.join("../docs/manual.md")).unwrap();
    let headings: Vec<&str> = manual
        .lines()
        .filter_map(|line| line.strip_prefix("## ").or(line.strip_prefix("### ")))
        .collect();
    for heading in &headings {
        assert!(
            SCENARIOS.iter().any(|(covered, ..)| covered == heading),
            "the manual's {heading:?} has no scenario: write one, and add it to SCENARIOS"
        );
    }
    for &(heading, file, scenario) in SCENARIOS {
        assert!(
            headings.contains(&heading),
            "{heading:?} is no heading of the manual any more"
        );
        let tests = std::fs::read_to_string(here.join(format!("tests/{file}.rs"))).unwrap();
        assert!(
            tests.contains(&format!("\nfn {scenario}()")),
            "tests/{file}.rs has no scenario `{scenario}`"
        );
    }
}
