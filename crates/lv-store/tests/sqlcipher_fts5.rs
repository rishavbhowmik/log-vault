//! Proves the build ships `SQLCipher` with FTS5, and that the file is unreadable without the key.

use rusqlite::Connection;

#[test]
fn encrypted_fts5_roundtrip() -> rusqlite::Result<()> {
    let path = std::env::temp_dir().join(format!("lv-test-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);

    {
        let db = Connection::open(&path)?;
        db.pragma_update(None, "key", "correct horse")?;
        db.execute_batch(
            "CREATE VIRTUAL TABLE fts USING fts5(body);
             INSERT INTO fts(body) VALUES ('met alice at the cafe');",
        )?;
        let hit: String =
            db.query_row("SELECT body FROM fts WHERE fts MATCH 'alice'", [], |r| r.get(0))?;
        assert_eq!(hit, "met alice at the cafe");
        let version: String = db.query_row("PRAGMA cipher_version", [], |r| r.get(0))?;
        assert!(!version.is_empty());
    }

    let raw = std::fs::read(&path).unwrap();
    assert!(!raw.starts_with(b"SQLite format 3"), "header must be encrypted");
    assert!(!raw.windows(5).any(|w| w == b"alice"), "plaintext leaked");

    let wrong = Connection::open(&path)?;
    wrong.pragma_update(None, "key", "wrong")?;
    assert!(wrong.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0)).is_err());

    std::fs::remove_file(&path).unwrap();
    Ok(())
}
