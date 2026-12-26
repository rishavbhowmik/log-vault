//! The report of a failed test, for the one who has to find out why.

use std::panic::{AssertUnwindSafe, catch_unwind};

use lv_e2e::App;

/// A test that fails leaves the message, the line of the step and a GIF. The
/// next time it passes they are gone.
#[test]
fn a_failure_is_reported() {
    let folder = std::env::temp_dir().join(format!("lv-e2e-report-{}", std::process::id()));
    let to = folder.clone();
    let step = line!() + 5;
    let failed = catch_unwind(AssertUnwindSafe(move || {
        let mut app = App::create("a_failure_is_reported");
        app.report_to(to);
        app.type_text("a calm evening");
        app.see("a loud morning");
    }));
    assert!(failed.is_err());
    let report = std::fs::read_to_string(folder.join("report.md")).unwrap();
    for text in [
        "**1 failed**",
        "### a_failure_is_reported",
        &format!("tests/report.rs:{step}"),
        "not on the screen: \"a loud morning\"",
        "a calm evening",
        "![a_failure_is_reported](a_failure_is_reported.gif)",
    ] {
        assert!(report.contains(text), "no {text:?} in:\n{report}");
    }
    let gif = folder.join("a_failure_is_reported.gif");
    assert!(std::fs::read(&gif).unwrap().starts_with(b"GIF8"));

    let mut app = App::new("a_failure_is_reported");
    app.report_to(folder.clone());
    drop(app);
    let report = std::fs::read_to_string(folder.join("report.md")).unwrap();
    assert!(report.contains("**0 failed** · 1 passed"), "{report}");
    assert!(!gif.exists());
    std::fs::remove_dir_all(folder).unwrap();
}
