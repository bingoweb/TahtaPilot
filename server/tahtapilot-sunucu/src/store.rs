//! The server's SQLite database: one file, one connection, one writer.

use std::{path::Path, time::Duration};

use rusqlite::{Connection, Transaction};

/// Applied in order; `user_version` counts them. Never edit one that has
/// been released, add the next.
const MIGRATIONS: [&str; 8] = [
    include_str!("../migrations/0001_init.sql"),
    include_str!("../migrations/0002_queue_seq.sql"),
    include_str!("../migrations/0003_reports.sql"),
    include_str!("../migrations/0004_lab.sql"),
    include_str!("../migrations/0005_field.sql"),
    include_str!("../migrations/0006_model2.sql"),
    include_str!("../migrations/0007_model1_gone.sql"),
    include_str!("../migrations/0008_computers.sql"),
];

/// Opens the database, making it or bringing it up to date where needed.
pub fn open(path: &Path) -> Result<Connection, Box<dyn std::error::Error>> {
    create_private(path)?;
    let mut conn = Connection::open(path)?;
    conn.busy_timeout(Duration::from_secs(5))?;
    conn.pragma_update(None, "foreign_keys", true)?;
    conn.pragma_update(None, "synchronous", "FULL")?;
    let mode: String = conn.query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0))?;
    if mode != "wal" {
        return Err(format!("the database stays in {mode} mode").into());
    }
    let tx = conn.transaction()?;
    migrate(&tx)?;
    tx.commit()?;
    Ok(conn)
}

fn migrate(tx: &Transaction) -> Result<(), Box<dyn std::error::Error>> {
    let version: i64 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    let done = usize::try_from(version)
        .ok()
        .filter(|v| *v <= MIGRATIONS.len())
        .ok_or_else(|| format!("unsupported schema version {version}"))?;
    for (n, sql) in MIGRATIONS.iter().enumerate().skip(done) {
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", i64::try_from(n + 1)?)?;
    }
    Ok(())
}

/// Makes the file for this user only, whatever the process umask.
fn create_private(path: &Path) -> std::io::Result<()> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    let mut options = std::fs::OpenOptions::new();
    options.append(true).create(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_database_is_complete_and_an_old_one_is_brought_up_to_date() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state/server.db");
        let conn = open(&path).unwrap();
        let version = |c: &Connection| -> i64 {
            c.query_row("PRAGMA user_version", [], |r| r.get(0))
                .unwrap()
        };
        assert_eq!(version(&conn), 8);
        drop(conn);

        // A board from before the last migrations keeps its row.
        let old = dir.path().join("old.db");
        let conn = Connection::open(&old).unwrap();
        for sql in &MIGRATIONS[..5] {
            conn.execute_batch(sql).unwrap();
        }
        conn.execute_batch(
            "PRAGMA user_version = 5;
             INSERT INTO boards (id, public_key, name, enrolled_at) VALUES ('a', x'01', 'Tahta', 1);",
        )
        .unwrap();
        drop(conn);
        let conn = open(&old).unwrap();
        let name: String = conn
            .query_row("SELECT name FROM boards", [], |r| r.get(0))
            .unwrap();
        assert_eq!((version(&conn), name.as_str()), (8, "Tahta"));
    }

    #[test]
    fn a_database_of_a_newer_server_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("server.db");
        open(&path)
            .unwrap()
            .pragma_update(None, "user_version", 9)
            .unwrap();
        assert!(open(&path).is_err());
    }
}
