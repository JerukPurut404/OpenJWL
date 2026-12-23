#![cfg(feature = "sqlite")]

use openjwl_jwpub::error::Error;
use openjwl_jwpub::inspect::{inspect_file, InspectOptions};
use openjwl_jwpub::limits::Limits;
use openjwl_jwpub::scratch::ScratchDir;
use std::fs;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

const MANIFEST: &[u8] =
    br#"{"publication":{"title":"Test Mag","symbol":"tm","language":1,"year":2024}}"#;

fn build_zip(entries: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut zw = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in entries {
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        zw.start_file(*name, opts).expect("start_file");
        zw.write_all(data).expect("write");
    }
    zw.finish().expect("finish").into_inner()
}

fn sample_db(dir: &Path) -> Vec<u8> {
    let p = dir.join("sample.db");
    let conn = rusqlite::Connection::open(&p).expect("open");
    conn.execute_batch(
        "CREATE TABLE Document(DocumentId INTEGER PRIMARY KEY, Title TEXT);
         CREATE TABLE Paragraph(ParagraphId INTEGER PRIMARY KEY, Html TEXT);
         INSERT INTO Paragraph(Html) VALUES ('<p>a</p>'), ('<p>b</p>');",
    )
    .expect("seed");
    drop(conn);
    fs::read(&p).expect("read db")
}

fn write_pub(dir: &ScratchDir, name: &str, bytes: &[u8]) -> PathBuf {
    let p = dir.path().join(name);
    fs::write(&p, bytes).expect("write fixture");
    p
}

#[test]
fn plaintext_publication_is_inspected() {
    let s = ScratchDir::new("it-plain").expect("scratch");
    let zip = build_zip(&[
        ("manifest.json", MANIFEST.to_vec()),
        ("pub.db", sample_db(s.path())),
        ("img/a.jpg", vec![0xFF, 0xD8, 0xFF, 0xE0, 0, 0, 0, 0]),
    ]);
    let p = write_pub(&s, "t.jwpub", &zip);
    let r = inspect_file(&p, &InspectOptions::default()).expect("inspect");

    let m = r.manifest.expect("manifest summary");
    assert_eq!(m.title.as_deref(), Some("Test Mag"));
    assert_eq!(m.language, Some(1));
    assert_eq!(r.databases.len(), 1);
    let para = r.databases[0]
        .report
        .tables
        .iter()
        .find(|t| t.name == "Paragraph")
        .expect("Paragraph table");
    assert_eq!(para.rows, Some(2));
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
}

#[test]
fn rejects_path_traversal() {
    let s = ScratchDir::new("it-trav").expect("scratch");
    let zip = build_zip(&[("../../etc/evil", b"x".to_vec())]);
    let p = write_pub(&s, "bad.jwpub", &zip);
    let err = inspect_file(&p, &InspectOptions::default()).expect_err("must reject");
    assert!(matches!(err, Error::UnsafeEntryName(_)));
}

#[test]
fn oversized_database_is_rejected_before_extraction() {
    let s = ScratchDir::new("it-big").expect("scratch");
    let zip = build_zip(&[("pub.db", sample_db(s.path()))]);
    let p = write_pub(&s, "big.jwpub", &zip);
    let _opts = InspectOptions::default();
    let opts = InspectOptions {
        limits: Limits {
            max_db_bytes: 1024,
            ..Limits::default()
        },
        ..InspectOptions::default()
    };
    let err = inspect_file(&p, &opts).expect_err("db over cap must be rejected");
    assert!(matches!(
        err,
        Error::LimitExceeded {
            what: "entry size",
            ..
        }
    ));
}

#[test]
fn zip_bomb_is_rejected() {
    let s = ScratchDir::new("it-bomb").expect("scratch");
    // SQLite magic (so it is extracted) followed by 10 MiB of zeros (highly compressible).
    let mut bomb = b"SQLite format 3\0".to_vec();
    bomb.resize(10 << 20, 0);
    let zip = build_zip(&[("bomb.db", bomb)]);
    let p = write_pub(&s, "bomb.jwpub", &zip);
    let err = inspect_file(&p, &InspectOptions::default()).expect_err("bomb must be rejected");
    assert!(matches!(
        err,
        Error::LimitExceeded {
            what: "compression ratio",
            ..
        }
    ));
}

#[test]
fn encrypted_looking_database_is_reported_not_crashed() {
    let s = ScratchDir::new("it-enc").expect("scratch");
    let noise: Vec<u8> = (0..8192u32)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8)
        .collect();
    let zip = build_zip(&[("encrypted.db", noise)]);
    let p = write_pub(&s, "enc.jwpub", &zip);
    let r = inspect_file(&p, &InspectOptions::default()).expect("inspect must not fail");
    assert!(r.databases.is_empty());
    assert!(
        r.warnings.iter().any(|w| w.contains("SQLCipher")),
        "{:?}",
        r.warnings
    );
}

#[test]
fn nested_archive_database_is_found() {
    let s = ScratchDir::new("it-nest").expect("scratch");
    let inner = build_zip(&[("content.db", sample_db(s.path()))]);
    let outer = build_zip(&[("manifest.json", MANIFEST.to_vec()), ("contents", inner)]);
    let p = write_pub(&s, "nest.jwpub", &outer);
    let r = inspect_file(&p, &InspectOptions::default()).expect("inspect");
    assert!(r.databases.iter().any(|d| d.path == "contents!/content.db"));
    assert!(r.entries.iter().any(|e| e.path == "contents"));
}
