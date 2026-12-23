//! SQLite schema inspection. Opened read-only with `query_only` and
//! `trusted_schema` off, so a malicious database cannot run functions or
//! write anything during inspection.
use std::fmt::Write as _;
use std::path::Path;

use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags};

use crate::error::Result;
use crate::inspect::{BlobSample, DatabaseReport, TableReport};
use crate::probe::describe_head;

/// Bytes sampled from a BLOB. Enough for every magic we recognise.
const BLOB_HEAD_LEN: i64 = 24;

pub fn describe(path: &Path, row_counts: bool, blob_samples: bool) -> Result<DatabaseReport> {
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    conn.execute_batch("PRAGMA query_only = ON; PRAGMA trusted_schema = OFF;")?;
    let user_version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;

    let objects = read_schema_objects(&conn)?;
    let mut report = DatabaseReport {
        user_version,
        tables: Vec::new(),
        index_count: 0,
        view_count: 0,
    };
    for (kind, name, sql) in objects {
        match kind.as_str() {
            "table" => {
                let columns = table_columns(&conn, &name)?;
                // Count and sampling failures (e.g. on virtual tables) are non-fatal.
                let rows = if row_counts {
                    count_rows(&conn, &name).ok()
                } else {
                    None
                };
                let samples = if blob_samples {
                    sample_blobs(&conn, &name, &columns)
                } else {
                    Vec::new()
                };
                report.tables.push(TableReport {
                    name,
                    columns,
                    rows,
                    create_sql: sql,
                    blob_samples: samples,
                });
            }
            "index" => report.index_count += 1,
            "view" => report.view_count += 1,
            _ => {}
        }
    }
    Ok(report)
}

fn read_schema_objects(conn: &Connection) -> Result<Vec<(String, String, Option<String>)>> {
    let mut stmt = conn.prepare("SELECT type, name, sql FROM sqlite_master ORDER BY type, name")?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, Option<String>>(2)?,
        ))
    })?;
    let out = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(out)
}

fn table_columns(conn: &Connection, table: &str) -> Result<Vec<(String, String)>> {
    let mut stmt = conn.prepare("SELECT name, type FROM pragma_table_info(?1)")?;
    let cols = stmt.query_map([table], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
    })?;
    let out = cols.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(out)
}

fn count_rows(conn: &Connection, table: &str) -> Result<i64> {
    let sql = format!("SELECT COUNT(*) FROM {}", quote_ident(table));
    let n = conn.query_row(&sql, [], |r| r.get::<_, i64>(0))?;
    Ok(n)
}

fn sample_blobs(conn: &Connection, table: &str, columns: &[(String, String)]) -> Vec<BlobSample> {
    columns
        .iter()
        .filter(|(_, ty)| ty.eq_ignore_ascii_case("BLOB"))
        .filter_map(|(col, _)| sample_one(conn, table, col).ok().flatten())
        .collect()
}

fn sample_one(conn: &Connection, table: &str, column: &str) -> Result<Option<BlobSample>> {
    let (t, c) = (quote_ident(table), quote_ident(column));
    let sql = format!(
        "SELECT typeof({c}), length({c}), substr({c}, 1, {BLOB_HEAD_LEN}) \
         FROM {t} WHERE {c} IS NOT NULL AND length({c}) > 0 LIMIT 1"
    );
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query([])?;
    let Some(row) = rows.next()? else {
        return Ok(None);
    };
    let stored_as: String = row.get(0)?;
    let byte_len: i64 = row.get(1)?;
    let head: Vec<u8> = match row.get_ref(2)? {
        ValueRef::Blob(b) | ValueRef::Text(b) => b.to_vec(),
        _ => Vec::new(),
    };
    Ok(Some(BlobSample {
        column: column.to_owned(),
        stored_as,
        byte_len,
        head_hex: hex(&head),
        guess: describe_head(&head),
    }))
}

fn hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(s, "{b:02x}");
    }
    s
}

fn quote_ident(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\"\""))
}
